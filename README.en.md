<p align="center"><img src="docs/assets/en/banner.svg" alt="Raksa OS — A secure Linux OS for the AI era" width="100%"></p>

<p align="center"><a href="README.md">ไทย</a> · <strong>English</strong> · <a href="README.ja.md">日本語</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.ru.md">Русский</a></p>

# Raksa OS

A Linux-based operating system that treats every app and AI agent as "untrusted" from the start and enforces permissions through a single central broker. It also bundles server services (file sharing, backup, calendar and, as planned, directory and device management) for the servers and workstations of small to mid-sized teams.

> **Status: under development.** Tested only in virtual machines and automated test suites. Not ready for real use. Not yet reviewed for security by outside experts.

## Why it exists

A typical operating system lets any program the user starts **do anything the user can do**. A program with malware, an extension with injected code, or an AI agent tricked by text on a web page can read a whole folder of documents, delete files, or send data out without anyone noticing. The more work we hand to AI agents, the bigger this hole gets.

Raksa OS flips the principle: **no permissions by default.** Everything an app does with files goes through the broker, which grants only what was asked, only for that folder, only for a short time, and records every request.

## What is better

| A typical system | Raksa OS |
| --- | --- |
| Apps can reach all of the user's files | Flatpak apps have access to the home folder and the whole machine switched off by default; they must ask the broker folder by folder |
| A permission, once given, stays | Permissions expire on their own (the policy sets a ceiling) and only work for the folder and kind of action requested |
| An AI agent can approve or confirm on the user's behalf | Deleting a file needs a person to click in a window the app cannot edit or click for; the approver must be the one configured program, run by the same user as the broker |
| No idea what an app has done | The audit log records every request, including refused ones, and can show whether it was altered afterwards |
| Install apps from any source | The app store is Flathub restricted to apps from verified developers; other sources are disabled at boot |
| A server opens whatever ports its services open | The firewall denies everything by default and opens only the internal network and only the necessary ports |
| Updates arrive on their own with no idea what changed | The base system and packages are pinned by digest/checksum; updates are taken after they pass tests and are committed as a batch |

## What it does

### 1. Permission broker for apps and AI agents (the heart of the project)

Written in Rust ([broker/](broker/)), run as a user-level service, not as root.

- **Identifies the requester from the kernel.** It uses process information reported by the kernel, and for Flatpak apps reads the app identity from the system's own records. It never trusts a name the app sends about itself.
- **"No rule = refuse" policy.** Each rule names a user + app + kind of action + folder + maximum time. The policy can raise the risk level, never lower it.
- **Three kinds of file work**
  - Read (low risk): done immediately if there is a rule
  - Write (medium risk): create a new file without accidentally overwriting an existing one, or overwrite an existing regular file; new files get mode 0600; no folders are created
  - Delete (high risk): only regular files, never folders; a person must approve
- **Common bypasses blocked.** Every file open uses `openat2` forbidding escape from the folder and following symbolic links, so `..`, absolute paths or planted links cannot lead to another file (each case is tested). The app receives an already-opened file, not a path.
- **Human approval gate.** High-risk work waits on a separate channel open only to the approver. The approver's program and user are checked, an app cannot approve itself, and a cap on pending requests stops the screen being flooded. No answer in time = refuse.
- **GTK4 approval window** ([approver-ui/](approver-ui/)) shows the app name from the verified identity, a risk-coloured badge, the folder and the duration. The Approve button is delayed 1 second to prevent mis-clicks, Deny is the default, and closing the window = deny. Text from the app is shown in a separate box labelled "unverified", with control characters stripped. The window is in Thai or English according to the machine's locale.

<p align="center"><img src="docs/assets/approve-dialog-en.png" alt="Approval window" width="420"></p>

- **Integrates with the GNOME desktop** ([portal/](portal/)). It is an xdg-desktop-portal backend for the Access interface. System permission questions from Flatpak apps (for example camera, location) end at the same approver and the same audit log. Tested with a real Flatpak app and a real xdg-desktop-portal.
- **Hash-chained audit log.** Each line holds the SHA-256 of the previous line. `raksa-perms verify` catches edits, deletions, insertions or swaps of lines in the middle of the file, and compares against an anchor saved elsewhere to catch truncation or a full rewrite (effective when the anchor is kept where the broker's user cannot change it).
- **Confining ordinary programs.** `raksa-run` uses Landlock to cut a non-Flatpak program's file rights down to what it obtained from the broker.
- **Admin tools.** `raksa-perms list | add | remove | log | verify` view and edit rules, read a plain-language summary of the audit log, and verify the chain.

Example rule ([broker/policy.example.toml](broker/policy.example.toml)):

```toml
[[rule]]
uid = 1000
app = "flatpak:org.mozilla.thunderbird"
action = "read"
resource = "/var/home/user/Documents/Reports"
max_ttl_s = 60
```

```sh
sudo raksa-perms add --uid 1000 --app flatpak:org.gnome.Papers --action read \
     --resource /var/home/user/Documents --ttl 120
raksa-perms log 20      # the latest 20 entries, readable
raksa-perms verify      # verify the audit chain
```

### 2. Desktop

- Fedora Silverblue (GNOME) image, read-only, updated as a batch and rollback-able (bootc)
- 9 default apps installed on first boot: Thunderbird, LibreOffice, Papers (PDF), Loupe (images), Showtime (video), Text Editor, Calculator, Calendar, Contacts
- The broker, portal and approval window ship in the image and start with the graphical session. The default policy is empty (every app is refused file access through the broker until an admin adds rules)
- SELinux enforcing, Secure Boot, TPM2, a deny-by-default firewall (checked in a virtual machine every time CI runs)
- A layer for the **NVIDIA Tesla V100** (driver branch 580; the kernel module is compiled at image build time and signed with the owner's key so it loads under Secure Boot). CI checks that the module is the proprietary one the V100 needs, that the signature matches the key, that the CUDA libraries are present, and that no secret key is left in the image

### 3. Server

A Fedora CoreOS image configured with Butane files ([image/](image/), [services/](services/)):

- **File sharing and Time Machine (Samba)** runs as a Podman container under systemd and SELinux, with an hourly Btrfs snapshot (the latest 48 kept), announced over mDNS
- **Second-disk copy** receives each round's snapshots
- **Calendar and contacts (Radicale)** CalDAV/CardDAV, open to the internal network only
- **Encrypted data and backup disks.** LUKS2 unlocks itself with TPM2 bound to the Secure Boot state; there is a recovery key the admin creates; after reinstalling the OS the existing data disk is reused; disks that are not ours are left untouched
- **Service confinement.** The firewall (nftables) denies by default, and our own SELinux policy lets Samba listen only on its own ports and open no outgoing connections. Tested from the attacker's side
- **Pinned versions.** The base image is pinned by digest and packages by checksum; security updates are not taken automatically

### 4. Software integrity tools

- **raksa-sign** ([tools/sign/](tools/sign/)) signs files with the quantum-resistant ML-DSA-65 paired with Ed25519 (both must pass). The real signing key is kept outside the repo
- **CI** ([.github/workflows/](.github/workflows/)) builds the images, boots them in a virtual machine with Secure Boot and TPM, and checks the real result on every change: the server image, the desktop, the GPU layer, the broker, the portal and the approval window

## Where it stands

| Part | Status |
| --- | --- |
| Server image: SELinux, Secure Boot, TPM2, firewall | ✅ Passes boot test |
| File sharing and Time Machine (Samba) · second-disk copy | ✅ Passes in a VM · not tried with a real Mac |
| Calendar and contacts (Radicale) | ✅ Passes in a VM · not tried with real devices |
| Encrypted data and backup disks (LUKS + TPM2) | ✅ Passes in a VM · protects against a removed disk, not a stolen machine |
| GNOME desktop with default apps | ✅ Boots and installs all apps in a VM · not tried in real use |
| App store Flathub (verified developers only) | 🚧 Configured, store screen not checked |
| App permissions restricted by default | ✅ Passes on a really booted system (VM) |
| Capability broker (Rust): read/write/delete files, approval gate, GTK approval window, GNOME portal backend, hash-chained audit | 🚧 Prototype, automated tests and VM checks pass · not tried on a real GNOME session · no independent security review |
| Quantum-resistant signing (ML-DSA-65 + Ed25519) | 🚧 Signs and verifies · target machines do not yet verify updates |
| NVIDIA Tesla V100 (driver layer over the desktop image) | 🚧 Builds and checks pass on CI (module signed) · not tried with a real card |
| FreeIPA, MDM, central settings page, AI drivers | ⬜ Not started |

## Try it

Needs Docker (the first run downloads about 850 MB of base images).

```sh
# Boot the server image
tests/boot/run.sh

# File sharing and calendar services
tests/boot/run.sh samba

# Capability broker (fmt, clippy, tests including a real approver and delete)
broker/test.sh

# Portal and approval window (virtual display)
portal/test.sh
approver-ui/test.sh

# App permission defaults
tests/desktop/sandbox-local.sh

# File signer
tools/sign/test.sh

# Desktop image (needs an x86_64 host and about 30 GB free)
tests/desktop/run.sh
```

## Goals

- Apps and AI agents can do only what they were clearly granted, for a short time, with a trail that can be audited afterwards
- The core system is read-only, updated as a batch and rollback-able
- Server services are configured from one settings page
- Build on existing open-source software; write new code only where nothing exists

## Architecture

<p align="center"><img src="docs/assets/en/architecture.svg" alt="Architecture" width="100%"></p>

Apps and AI agents reach the system only through the broker. The highlighted boxes are what has to be written from scratch (the picture shows the target; not every layer exists yet).

## Roadmap

<p align="center"><img src="docs/assets/en/roadmap.svg" alt="Roadmap" width="100%"></p>

Durations are estimates for a team of 3. If a phase misses its criteria, fix it before moving on.

## How one permission request works

The parts already built (files: read, write, delete) work like this for real. What is not built yet is sending data out over the network and enforcement with seccomp.

1. An app or agent states what it wants to do (read/write/delete), on which folder, and for how many seconds
2. The broker learns who is asking from the kernel (it does not trust the name the app gives) and checks the policy. No rule = refuse
3. Low-risk work (read) happens immediately; medium risk (write) happens when there is a rule; high risk (delete, and rules an admin raised) needs a person to click Approve in the approval window. No answer, or no approval channel = refuse
4. A short-lived token is issued, valid only for that folder and kind of work. The app receives an already-opened file from the broker; it does not open it itself
5. Every request and result (including refused ones) is written to the hash-chained audit log

An AI cannot approve for itself, and text from documents or web pages an agent reads counts as data, not as instructions from the user. Text an app attaches to an approval request is shown in a separate box labelled "unverified".

## What will run on it (planned, not complete)

| Type | How it runs | Starts in phase |
| --- | --- | --- |
| Web apps | Browser in a sandbox | 1 |
| Linux programs | Flatpak through the broker | 2 |
| Server-side software | Rootless Podman | 2 |
| Windows programs | Wine or Proton (experimental) | 4 |
| Android apps | Waydroid in a microVM (experimental) | After phase 4 |
| macOS programs | Not supported | — |

## Limitations

What this system does **not** do, or does not yet do (stated plainly):

- It does not protect against unpublished vulnerabilities in the Linux kernel, or physical attacks on devices
- An app that does not run in Flatpak or `raksa-run`, and runs as the same user, can impersonate or bypass the broker. Untrusted apps must run in Flatpak or `raksa-run` only
- The X11 and network channels of Flatpak apps are still open, and "send data out over the network" does not yet go through the broker
- An audit log kept in the same user's folder can be overwritten whole; this is caught only when an anchor is kept elsewhere, and there is no automatic anchoring yet
- One delete approval covers the whole folder until the token expires (not file by file); keep the time short
- The main system disk is not encrypted; only the data and backup disks are, and a stolen whole machine is not covered
- The approval window has not been tried on a real GNOME session; nothing has been tried with a real Mac, calendar devices or a V100 card
- x86_64 only (the desktop image was also built on arm64 on a development machine but its boot was not tested)

## License

Code written for this project is under Apache-2.0 ([LICENSE](LICENSE)). Other services keep their own licenses.

## Documents

- [Full design document](docs/) (in Thai) — threats, components, plan, risks
- [Broker](broker/README.md) · [portal](portal/README.md) · [approval window](approver-ui/README.md) · [server services](services/README.md) · [raksa-sign](tools/sign/README.md) (all in Thai)
- [LLM wiki](wiki/index.md) — work log and decisions (Thai)
