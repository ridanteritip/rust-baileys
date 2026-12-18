# native/ — partial Rust rewrite

Crate Rust untuk **rust-baileys** (fork parsial dari
[elaina-baileys](https://github.com/rexxzyid/elaina-baileys) oleh RexxHayanasi,
`@rexxhayanasidev/elaina-baileys`). Kredit upstream tetap seperti di `README.md`
dan `NOTICE.md` — jangan dihapus.

## Layout

| Path | Isi |
|---|---|
| `Cargo.toml` | workspace (`crates/*`) |
| `crates/baileys-core/` | logika murni Rust tanpa dependensi (mudah diuji `cargo test`) |
| `crates/baileys-node/` | binding [napi-rs](https://napi.rs) → `baileys-node.node` (cdylib) |

Tahap pertama: port `src/WABinary/jid-utils.js` (`jid_decode`, `jid_encode`,
`jid_normalized_user`). Belum ada yang di-wire ke `src/index.js`; export ESM
bawaan tidak berubah sampai modul native terbukti setara.

## Perintah

```bash
npm run build:rust   # cargo build --release + salin .node ke native/baileys-node.node
npm run test:rust    # cargo test untuk baileys-core
```

Butuh Rust ≥ 1.77 dan `cargo` di PATH. Hasil build ada di `native/target/`
(ignored) dan `native/baileys-node.node` (ignored lewat `*.node`).

## Konvensi

- Tanpa komentar `//` di kode kecuali menjelaskan hal yang tak terbaca dari kode
  (aturan `AGENTS.md` upstream).
- Nama fungsi Rust snake_case; binding napi memakai nama yang sama dengan JS
  (`jid_normalized_user` ↔ `jidNormalizedUser` dipetakan di sisi JS loader nanti).
- Setiap perilaku baru wajib punya unit test di `crates/baileys-core`.
