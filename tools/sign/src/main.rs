//! raksa-sign เซนและตรวจไฟล์ปล่อยรุ่นด้วย ML-DSA-65 (ทนคอมพิวเตอร์ควอนตัม) คู่กับ Ed25519ph
//! ต้องผ่านทั้งสองลายเซ็น: ตัวใดตัวหนึ่งถูกพบช่องโหว่ อีกตัวยังกันไว้

use base64::{engine::general_purpose::STANDARD, Engine};
use ed25519_dalek::{Signature as EdSignature, SigningKey as EdSigningKey, VerifyingKey as EdKey};
use getrandom::SysRng;
use ml_dsa::{EncodedVerifyingKey, MlDsa65, Seed, Signature, SigningKey, VerifyingKey};
use serde::{de::DeserializeOwned, Deserialize, Serialize};
use sha2::{Digest, Sha512};
use std::{
    fs, io, io::Read, io::Write, os::unix::fs::OpenOptionsExt, path::Path, process::ExitCode,
};

// context แยกลายเซ็นของไฟล์ออกจากการใช้กุญแจเพื่อจุดประสงค์อื่น (เช่น audit log ในอนาคต)
const CONTEXT: &[u8] = b"raksa-file-v1";

type Result<T> = std::result::Result<T, Box<dyn std::error::Error>>;

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PrivateKey {
    mldsa65_seed: String,
    ed25519_seed: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct PublicKey {
    mldsa65: String,
    ed25519: String,
}

#[derive(Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
struct SignatureFile {
    mldsa65: String,
    ed25519: String,
}

fn read_json<T: DeserializeOwned>(path: &Path) -> Result<T> {
    let data = fs::read(path).map_err(|e| format!("{}: {e}", path.display()))?;
    Ok(serde_json::from_slice(&data).map_err(|e| format!("{}: {e}", path.display()))?)
}

// ไม่เขียนทับของเดิม: กุญแจที่หายคือเซนรุ่นใหม่ไม่ได้อีก
fn create_json<T: Serialize>(path: &Path, mode: u32, value: &T) -> Result<()> {
    let mut data = serde_json::to_vec(value)?;
    data.push(b'\n');
    let mut file = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .mode(mode)
        .open(path)
        .map_err(|e| format!("{}: {e}", path.display()))?;
    file.write_all(&data)?;
    file.sync_all()?;
    Ok(())
}

fn bytes<const N: usize>(text: &str, what: &str) -> Result<[u8; N]> {
    let raw = STANDARD.decode(text)?;
    Ok(raw.try_into().map_err(|_| format!("{what} ผิดขนาด"))?)
}

// เซน digest ของไฟล์ ไฟล์ภาพระบบใหญ่จึงไม่ต้องอ่านเข้าหน่วยความจำทั้งก้อน
fn digest(path: &Path) -> Result<Sha512> {
    let mut file = fs::File::open(path).map_err(|e| format!("{}: {e}", path.display()))?;
    let mut hash = Sha512::new();
    let mut chunk = vec![0u8; 1 << 16];
    loop {
        match file.read(&mut chunk)? {
            0 => break,
            n => hash.update(&chunk[..n]),
        }
    }
    Ok(hash)
}

fn sig_path(file: &Path) -> std::path::PathBuf {
    let mut name = file.as_os_str().to_owned();
    name.push(".sig");
    name.into()
}

fn keygen(private: &Path, public: &Path) -> Result<()> {
    let (mut ml_seed, mut ed_seed) = ([0u8; 32], [0u8; 32]);
    getrandom::fill(&mut ml_seed)?;
    getrandom::fill(&mut ed_seed)?;
    let ml = SigningKey::<MlDsa65>::from_seed(&Seed::from(ml_seed));
    let ed = EdSigningKey::from_bytes(&ed_seed);
    create_json(
        private,
        0o600,
        &PrivateKey {
            mldsa65_seed: STANDARD.encode(ml_seed),
            ed25519_seed: STANDARD.encode(ed_seed),
        },
    )?;
    create_json(
        public,
        0o644,
        &PublicKey {
            mldsa65: STANDARD.encode(ml.expanded_key().verifying_key().encode()),
            ed25519: STANDARD.encode(ed.verifying_key().to_bytes()),
        },
    )
}

fn sign(private: &Path, file: &Path) -> Result<()> {
    let key: PrivateKey = read_json(private)?;
    let ml_seed: [u8; 32] = bytes(&key.mldsa65_seed, "กุญแจ ML-DSA")?;
    let ed = EdSigningKey::from_bytes(&bytes(&key.ed25519_seed, "กุญแจ Ed25519")?);
    let ml = SigningKey::<MlDsa65>::from_seed(&Seed::from(ml_seed));
    let hash = digest(file)?;
    // แบบสุ่ม (hedged) ตามค่าแนะนำของ FIPS 204
    let ml_sig = ml
        .expanded_key()
        .sign_randomized(&hash.clone().finalize(), CONTEXT, &mut SysRng)
        .map_err(|e| format!("เซน ML-DSA ไม่ได้: {e}"))?;
    let ed_sig = ed.sign_prehashed(hash, Some(CONTEXT))?;
    let out = sig_path(file);
    match fs::remove_file(&out) {
        Err(e) if e.kind() != io::ErrorKind::NotFound => return Err(e.into()),
        _ => {}
    }
    create_json(
        &out,
        0o644,
        &SignatureFile {
            mldsa65: STANDARD.encode(ml_sig.encode()),
            ed25519: STANDARD.encode(ed_sig.to_bytes()),
        },
    )
}

fn verify(public: &Path, file: &Path) -> Result<()> {
    let key: PublicKey = read_json(public)?;
    let sig: SignatureFile = read_json(&sig_path(file))?;
    let ml_raw = STANDARD.decode(&key.mldsa65)?;
    let ml_key = EncodedVerifyingKey::<MlDsa65>::try_from(ml_raw.as_slice())
        .map_err(|_| "กุญแจสาธารณะ ML-DSA ผิดขนาด")?;
    let ml_key = VerifyingKey::<MlDsa65>::decode(&ml_key);
    let ed_key = EdKey::from_bytes(&bytes(&key.ed25519, "กุญแจสาธารณะ Ed25519")?)?;
    let ml_sig = STANDARD.decode(&sig.mldsa65)?;
    let ml_sig =
        Signature::<MlDsa65>::try_from(ml_sig.as_slice()).map_err(|_| "ลายเซ็น ML-DSA ไม่ผ่าน")?;
    let ed_sig = EdSignature::from_bytes(&bytes(&sig.ed25519, "ลายเซ็น Ed25519")?);
    let hash = digest(file)?;
    if !ml_key.verify_with_context(&hash.clone().finalize(), CONTEXT, &ml_sig) {
        return Err("ลายเซ็น ML-DSA ไม่ผ่าน".into());
    }
    ed_key
        .verify_prehashed_strict(hash, Some(CONTEXT), &ed_sig)
        .map_err(|e| format!("ลายเซ็น Ed25519 ไม่ผ่าน: {e}"))?;
    Ok(())
}

fn run(args: &[std::ffi::OsString]) -> Result<()> {
    if let [command, a, b] = args {
        let (a, b) = (Path::new(a), Path::new(b));
        match command.to_str() {
            Some("keygen") => return keygen(a, b),
            Some("sign") => return sign(a, b),
            Some("verify") => return verify(a, b),
            _ => {}
        }
    }
    Err("usage: raksa-sign keygen <private> <public> | sign <private> <file> | verify <public> <file>".into())
}

fn main() -> ExitCode {
    let args: Vec<_> = std::env::args_os().skip(1).collect();
    match run(&args) {
        Ok(()) => ExitCode::SUCCESS,
        Err(e) => {
            eprintln!("{e}");
            ExitCode::FAILURE
        }
    }
}
