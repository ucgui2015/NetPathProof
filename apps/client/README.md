# NetPathProof client

One UI for Windows, macOS, Android and iOS: Svelte 5 in a Tauri 2 shell. All checking happens in the
Rust core (`crates/core`); this package is the user interface and the platform glue.

## Work on the UI without building the native app

```bash
pnpm install
pnpm dev:client
```

Open http://localhost:1420. A demo backend answers in the browser, so every screen and every language
can be reviewed on any machine. Demo codes: `0123-4567-89AB-CDEF` succeeds; codes ending in `Z`, `Y`, `X`
show the expired, altered and platform-unavailable errors.

## Build the native app

Needs Rust, plus the usual Tauri prerequisites for each platform.

```bash
pnpm --filter @netpathproof/client tauri dev                        # desktop, development
pnpm --filter @netpathproof/client tauri dev --features dev-keys    # accepts codes signed with the public test key
pnpm --filter @netpathproof/client tauri build                      # desktop installer for the current system
pnpm --filter @netpathproof/client tauri android init               # once, needs Android SDK and NDK
pnpm --filter @netpathproof/client tauri ios init                   # once, needs Xcode
```

`src-tauri/gen/` (the generated Android and iOS projects) is not committed yet.

## Layout

| Path | What |
| --- | --- |
| `src/lib/backend.ts` | The only place that talks to the shell. Tauri commands or the demo backend |
| `src/lib/i18n.svelte.ts` | Locale state, message lookup, text direction |
| `src/lib/types.ts` | Data shapes shared with the core |
| `src/screens/` | Home, Consent, Running, Result, Settings |
| `src-tauri/src/lib.rs` | Tauri commands. Each one re-verifies its input in the core |

## Rules for UI changes

- Text comes from `i18n/locales`. No sentences in components.
- Use logical CSS properties (`margin-inline-start`, not `margin-left`).
- Codes, hosts, addresses, emails and numbers go in an element with class `tech`, which keeps them left-to-right.
- The UI never sends a configuration to the shell. It sends what the user typed, and the core verifies it.

The app icon in `src-tauri/icons` is a placeholder generated from `src-tauri/app-icon.png`.
