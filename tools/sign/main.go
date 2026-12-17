// raksa-sign เซนและตรวจไฟล์ปล่อยรุ่นด้วย ML-DSA-65 (ทนคอมพิวเตอร์ควอนตัม) คู่กับ Ed25519
// ต้องผ่านทั้งสองลายเซ็น: ตัวใดตัวหนึ่งถูกพบช่องโหว่ อีกตัวยังกันไว้
package main

import (
	"bytes"
	"crypto/ed25519"
	"crypto/mldsa"
	"crypto/rand"
	"crypto/sha512"
	"encoding/json"
	"errors"
	"fmt"
	"io"
	"os"
)

// context แยกลายเซ็นของไฟล์ออกจากการใช้กุญแจเพื่อจุดประสงค์อื่น (เช่น audit log ในอนาคต)
const signContext = "raksa-file-v1"

type privateKey struct {
	MLDSA65 []byte `json:"mldsa65_seed"`
	Ed25519 []byte `json:"ed25519_seed"`
}

type publicKey struct {
	MLDSA65 []byte `json:"mldsa65"`
	Ed25519 []byte `json:"ed25519"`
}

type signature struct {
	MLDSA65 []byte `json:"mldsa65"`
	Ed25519 []byte `json:"ed25519"`
}

func readJSON(path string, v any) error {
	data, err := os.ReadFile(path)
	if err != nil {
		return err
	}
	d := json.NewDecoder(bytes.NewReader(data))
	d.DisallowUnknownFields()
	if err := d.Decode(v); err != nil {
		return fmt.Errorf("%s: %w", path, err)
	}
	return nil
}

// ไม่เขียนทับของเดิม: กุญแจที่หายคือเซนรุ่นใหม่ไม่ได้อีก
func createJSON(path string, mode os.FileMode, v any) error {
	data, err := json.Marshal(v)
	if err != nil {
		return err
	}
	f, err := os.OpenFile(path, os.O_WRONLY|os.O_CREATE|os.O_EXCL, mode)
	if err != nil {
		return err
	}
	_, err = f.Write(append(data, '\n'))
	return errors.Join(err, f.Close())
}

// เซน digest ของไฟล์ ไฟล์ภาพระบบใหญ่จึงไม่ต้องอ่านเข้าหน่วยความจำทั้งก้อน
func digest(path string) ([]byte, error) {
	f, err := os.Open(path)
	if err != nil {
		return nil, err
	}
	defer f.Close()
	h := sha512.New()
	if _, err := io.Copy(h, f); err != nil {
		return nil, err
	}
	return h.Sum(nil), nil
}

func keygen(privPath, pubPath string) error {
	m, err := mldsa.GenerateKey(mldsa.MLDSA65())
	if err != nil {
		return err
	}
	edPub, edPriv, err := ed25519.GenerateKey(rand.Reader)
	if err != nil {
		return err
	}
	if err := createJSON(privPath, 0o600, privateKey{m.Bytes(), edPriv.Seed()}); err != nil {
		return err
	}
	return createJSON(pubPath, 0o644, publicKey{m.PublicKey().Bytes(), edPub})
}

func sign(privPath, file string) error {
	var k privateKey
	if err := readJSON(privPath, &k); err != nil {
		return err
	}
	m, err := mldsa.NewPrivateKey(mldsa.MLDSA65(), k.MLDSA65)
	if err != nil {
		return err
	}
	if len(k.Ed25519) != ed25519.SeedSize {
		return errors.New("กุญแจ Ed25519 ผิดขนาด")
	}
	sum, err := digest(file)
	if err != nil {
		return err
	}
	ms, err := m.Sign(nil, sum, &mldsa.Options{Context: signContext})
	if err != nil {
		return err
	}
	es, err := ed25519.NewKeyFromSeed(k.Ed25519).Sign(nil, sum, &ed25519.Options{Context: signContext})
	if err != nil {
		return err
	}
	out := file + ".sig"
	if err := os.Remove(out); err != nil && !errors.Is(err, os.ErrNotExist) {
		return err
	}
	return createJSON(out, 0o644, signature{ms, es})
}

func verify(pubPath, file string) error {
	var k publicKey
	var s signature
	if err := readJSON(pubPath, &k); err != nil {
		return err
	}
	if err := readJSON(file+".sig", &s); err != nil {
		return err
	}
	m, err := mldsa.NewPublicKey(mldsa.MLDSA65(), k.MLDSA65)
	if err != nil {
		return err
	}
	// ed25519 panic เมื่อกุญแจผิดขนาด
	if len(k.Ed25519) != ed25519.PublicKeySize {
		return errors.New("กุญแจสาธารณะ Ed25519 ผิดขนาด")
	}
	sum, err := digest(file)
	if err != nil {
		return err
	}
	if err := mldsa.Verify(m, sum, s.MLDSA65, &mldsa.Options{Context: signContext}); err != nil {
		return fmt.Errorf("ลายเซ็น ML-DSA ไม่ผ่าน: %w", err)
	}
	if err := ed25519.VerifyWithOptions(k.Ed25519, sum, s.Ed25519, &ed25519.Options{Context: signContext}); err != nil {
		return fmt.Errorf("ลายเซ็น Ed25519 ไม่ผ่าน: %w", err)
	}
	return nil
}

func run(args []string) error {
	if len(args) == 3 {
		switch args[0] {
		case "keygen":
			return keygen(args[1], args[2])
		case "sign":
			return sign(args[1], args[2])
		case "verify":
			return verify(args[1], args[2])
		}
	}
	return errors.New("usage: raksa-sign keygen <private> <public> | sign <private> <file> | verify <public> <file>")
}

func main() {
	if err := run(os.Args[1:]); err != nil {
		fmt.Fprintln(os.Stderr, err)
		os.Exit(1)
	}
}
