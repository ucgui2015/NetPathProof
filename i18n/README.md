# i18n

Message catalogs shared by the client UI and the Rust core.

- `locales.json` lists the supported locales and their writing direction.
- `locales/<code>.json` holds the messages. `en.json` is the reference.

Rules, in short:

- One key is one complete sentence. Do not build sentences from several keys.
- Placeholders look like `{name}`. No plural forms: write "Passed: {ok}", not "{ok} checks passed".
- Keep technical terms such as Ping, VPN, Wi-Fi, UTC and QR untranslated.
- Every error code in `spec/report-v1.md` needs an `error.<code>` message.

Check your changes from the repository root:

```bash
node scripts/check-i18n.mjs
```

The current translations other than English are drafts and need review by native speakers.
See `docs/i18n.md` for the full design (in Chinese).
