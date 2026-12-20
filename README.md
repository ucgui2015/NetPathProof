# NetPathProof

**English** | [简体中文](README.zh-CN.md)

An open-source network check that a business can ask its users to run, with the user's consent, and with
no data kept by the platform.

## Background

When a user reports "it does not connect" or "it is slow", the business behind the service usually cannot
see the user's network. Support staff ask for screenshots of `ping` and `traceroute`, most users cannot
produce them, and users have little reason to trust a diagnostic tool that a company sends them.

NetPathProof helps enterprises and service providers check a user's network, on three conditions:

- **The user authorizes every check.** Before anything runs, the app shows who is asking, exactly what
  will be tested, what the report will contain and who will receive it. Nothing runs without the user's
  agreement, and nothing leaves the device until the user has read the report and chosen to send it.
- **The platform records nothing about users.** The report goes from the user straight to the service
  provider, by the user's own mail app or as an exported file. It never passes through the platform. The
  platform does not receive, store or log check results or any information about a user's network.
- **The app only looks.** It observes the network and never changes a setting on the user's device: no
  proxy, DNS, route, certificate or VPN changes, no elevated rights, no background services. If a VPN or
  proxy is active, the report says so; the app does not switch it off.

The client is open source so that these claims can be verified rather than taken on trust.

## How it works

1. A service provider configures a check: which of its own hosts to test, and where the report should go.
2. The platform signs the configuration and returns a check code, as a link or QR code.
3. The provider gives the code to the user who has a problem.
4. The user opens it in NetPathProof, reviews the request and agrees.
5. The app runs the check on the user's device and shows the results.
6. The user sends the report to the provider, or keeps it.

The link and QR forms carry the whole signed configuration, so the user's device never needs to contact
the platform. This matters in the regions the project is built for: places where networks are throttled,
blocked or otherwise unreliable.

An optional 16-character short code is planned for cases where a link is inconvenient. That form does
contact the platform, only to fetch the encrypted configuration; results are never involved.

The app also refuses to probe private and local addresses, so a check code cannot be used to scan a
user's home or office network.

## Status

**Foundation.** The formats, the shared core, the first two probes (name lookup and TCP connection), VPN
and proxy detection, and the full UI flow exist and are tested. Nothing is released yet.

| Planned for the first release | |
| --- | --- |
| Platforms | Windows, macOS, Android, iOS |
| Languages | English, 简体中文, 繁體中文, 日本語, Русский, فارسی, العربية, Türkçe |

Verified so far: the core and CLI on macOS, the desktop client on macOS, the issuing service, and the UI
in all eight languages including right-to-left layout. Windows, Android and iOS builds have not been
produced yet. Translations other than English are drafts awaiting native review.

## What is here

| Path | What | State |
| --- | --- | --- |
| `docs/` | Product analysis, architecture, i18n design, [automated development pipeline](docs/automation.md) (in Chinese) | written |
| `spec/` | Check-code and report specifications, JSON Schemas, shared test vectors | draft v1 |
| `crates/core` | Shared Rust core: check codes, signature verification, target policy, probes, reports | DNS and TCP probes, proxy detection |
| `crates/cli` | `npp` command-line client | working |
| `apps/client` | Client for Windows, macOS, Android, iOS (Tauri 2 + Svelte 5) | UI flow in 8 languages |
| `server/issuer` | Check-code issuing service (TypeScript, WebCrypto, Workers-compatible) | library and tests, HTTP skeleton |
| `i18n/` | Message catalogs shared by the UI and the core | 8 languages |
| `presets/` | Targets for the free basic check | development sample |

Start with [docs/architecture.md](docs/architecture.md).

## Try it

Requirements: Node 24 and pnpm for the web parts, a stable Rust toolchain for the core and the CLI.

```bash
pnpm install
node scripts/check-i18n.mjs        # locale files are complete
pnpm test:issuer                   # issuing service tests
pnpm dev:client                    # UI in the browser with a demo backend, http://localhost:1420
```

```bash
cargo test                         # core and CLI
cargo run -p npp-cli -- basic      # free basic check against preset targets
```

Sign a sample configuration with the public test key and run it:

```bash
pnpm --filter @netpathproof/issuer issue-dev ../../examples/config.sample.json
cargo run -p npp-cli --features dev-keys -- run '<the link printed above>'
```

The test key is public. Builds with `dev-keys` are for development and must not be distributed.

## Design in one paragraph

A check code is 80 random bits. The configuration is signed by the platform (Ed25519) and encrypted with a
key derived from the code (HKDF-SHA256, AES-256-GCM). It travels as a link or QR code that works with no
server at all, or as a 16-character code that the client exchanges for the ciphertext. The client verifies
the signature, shows who is asking and what will be tested, refuses private and local targets, runs the
probes, and produces a language-neutral report. The user sends it from their own mail app or exports the file.

## License

Apache-2.0. See [LICENSE](LICENSE).
