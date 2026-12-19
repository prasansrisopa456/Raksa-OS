<p align="center"><img src="docs/assets/en/banner.svg" alt="Raksa OS — A secure Linux OS for the AI era" width="100%"></p>

<p align="center"><a href="README.md">ไทย</a> · <strong>English</strong> · <a href="README.ja.md">日本語</a> · <a href="README.zh-CN.md">简体中文</a> · <a href="README.ru.md">Русский</a></p>

# Raksa OS

A Linux-based operating system that treats every app and AI agent as untrusted from the start and grants permissions through a single broker. It bundles server services (directory, device management, file sharing, backup) for the servers and workstations of small and mid-sized teams.

> **Status: in development.** Tested in virtual machines only. Not ready for real use.

## Where it stands

| Part | Status |
| --- | --- |
| Server image: SELinux, Secure Boot, TPM2, firewall | ✅ Passes boot tests |
| File sharing and Time Machine (Samba) · second-disk copy | ✅ Passes in a VM · not tried with a real Mac |
| Calendar and contacts (Radicale) | ✅ Passes in a VM · not tried with real devices |
| Data and backup disk encryption (LUKS + TPM2) | ✅ Passes in a VM · protects a removed disk, not a stolen machine |
| GNOME desktop with default apps | ✅ Boots and installs all apps in a VM · not yet used by hand |
| Flathub app store (verified developers only) | 🚧 Configured, store screen not checked |
| App permissions restricted by default | ✅ Passes in a booted VM |
| Capability broker (Rust): read/write/delete files, approval gate, GTK approval window, GNOME portal backend, hash-chained audit | 🚧 Prototype, automated tests and VM checks pass · not tried on a real GNOME session · no independent security review |
| Post-quantum file signing (ML-DSA-65 + Ed25519) | 🚧 Signs and verifies · devices do not check updates yet |
| NVIDIA Tesla V100 (driver layer over the desktop image) | 🚧 Builds and checks pass on CI (module signed) · not tried with a real card |
| FreeIPA, MDM, central admin UI, AI drivers | ⬜ Not started |

## Try it

Docker is required (the first run downloads a base image of about 850 MB).

```sh
# Boot the server image
tests/boot/run.sh

# File sharing and calendar services
tests/boot/run.sh samba

# Capability broker
broker/test.sh

# App permission defaults
tests/desktop/sandbox-local.sh

# File signer
tools/sign/test.sh

# Desktop image (needs an x86_64 host and about 30 GB free)
tests/desktop/run.sh
```

## Goals

- Apps and AI agents can do only what they were explicitly granted, for a short time, with an audit trail
- A read-only core system, updated as one unit and able to roll back
- Server services configured from one admin UI
- Build on existing open source and write only what is missing

## Architecture

<p align="center"><img src="docs/assets/en/architecture.svg" alt="Architecture" width="100%"></p>

Apps and AI agents reach the system only through the broker. The highlighted box is what we write ourselves. (The diagram shows the target; not every layer exists yet.)

## Roadmap

<p align="center"><img src="docs/assets/en/roadmap.svg" alt="Roadmap" width="100%"></p>

Durations are estimates for a team of three. A phase that misses its exit test is fixed before the next one starts.

## How one permission request works (planned)

1. The app or agent states what it wants to do, to what, and for how long
2. The broker checks policy and rates the risk
3. Low-risk actions run at once; high-risk ones (deleting files, sending data out, buying) need a person to approve
4. A narrow grant is issued and enforced on the process with Landlock or seccomp
5. The request and its result go to the audit log

An AI cannot approve its own request, and text an agent reads in a document or web page is data, not an instruction from the user.

## What will run on it (planned)

| Type | How | From phase |
| --- | --- | --- |
| Web apps | Sandboxed browser | 1 |
| Linux programs | Flatpak through the broker | 2 |
| Server software | Rootless Podman | 2 |
| Windows programs | Wine or Proton (experimental) | 4 |
| Android apps | Waydroid in a microVM (experimental) | after 4 |
| macOS programs | Not supported | — |

## Limitations

- No protection against undisclosed Linux kernel vulnerabilities or physical attacks on the device
- x86_64 only

## License

Code written for this project is Apache-2.0 ([LICENSE](LICENSE)). Bundled services keep their own licenses.

## Documents

- [Full design document](docs/) (in Thai) — threats, components, plan, risks
- [LLM wiki](wiki/index.md) (in Thai) — work log and decisions
