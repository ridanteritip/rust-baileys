# bench/

Baseline Fase 0 rust-anything — dijalankan `node bench/bench.mjs`, Node v26.13.0, Windows x64.

| Kasus | µs/op | Catatan |
| --- | ---: | --- |
| encode bridge 300B | 21,4 | Wasm `encodeNode` (node "safe" ≥ 128 B) |
| encode js 300B | 30,8 | jalur JS `encodeBinaryNodeInner` |
| decode 345B | 9,6 | `decodeBinaryNode` (JS + cek flag decompress) |
| encode bridge 4000B | 19,4 | |
| encode js 4000B | 132,7 | |
| decode 4045B | 9,2 | |
| encode bridge 30000B | 54,9 | |
| encode js 30000B | 956,9 | |
| decode 30045B | 7,6 | |
| jidNormalizedUser | 0,90 | 1000 panggilan per iterasi bench |
| jidDecode | 0,71 | 1000 panggilan per iterasi bench (JS) |
| proto Message decode | 2,3 | `WAProto.Message.decode` |
| proto Message encode | 6,9 | decode + encode |

`rust-anything profile . -- node bench/bench.mjs` — 72% waktu di kode repo:
`encodeBinaryNode` 38% (di dalamnya `encodeBinaryNodeInner` 32%, `pushBytes` 25% = jalur JS),
`jidDecode` 29% (dulu; lihat catatan napi di bawah), `decodeBinaryNode` 2%.

Catatan temuan:

- `jidDecode`/`jidEncode`/`jidNormalizedUser` **tidak** memakai napi: `jidDecode` native 3,83 µs/op vs JS 0,71 µs/op (napi bikin objek JS per panggilan mahal). `native/` tetap ada untuk kandidat berikutnya yang ber-boundary besar (buffer → struct kecil).
- `decodeNode` dari Wasm bridge + `toJSON()` juga tidak dipakai: decode inti 6 µs (mirip JS 7,7 µs) tapi `toJSON()` menambah 35–77 µs (serde_json → JSON → parse).
- `src/WABinary/encode.js` jalur JS (node < 128 B atau attr non-string) = kandidat Fase 1 utama.
- `proto Message` protobufjs sudah 2–3 µs → bukan kandidat.

## Fase 1 — setelah encode diperluas ke bridge

`npm run bench` (satu run, noise ±50% untuk ukuran kecil):

| Kasus | µs/op |
| --- | ---: |
| encode default 40B | 15,3 |
| encode js 40B | 8,7 |
| encode default 100B | 19,7 |
| encode js 100B | 11,7 |
| encode default 300B | 13,1 |
| encode js 300B | 21,2 |
| encode default 4000B | 20,2 |
| encode js 4000B | 141,6 |
| encode default 30000B | 80,6 |
| encode js 30000B | 958,7 |
| decode 345B / 4045B / 30045B | 9,9 / 8,6 / 7,6 |
| jidNormalizedUser | 0,39 per panggilan |
| jidDecode | 0,40 per panggilan |

- `BRIDGE_MIN_BYTES` 128 → **96**: ukur langsung (warmup, 20k iter) bridge kalah tipis di ≤64B
  (rasio JS/bridge 0,84–0,97), imbang di 100B (1,05), menang di 128B+ (1,33–1,50).
- Bridge punya perilaku beda dari encoder JS untuk: attr bernilai `''` (bridge skip, JS tulis),
  JID dengan `_`/`:` di bagian user (bridge tulis mentah / pilih JID_PAIR beda), `tag: ''`
  (bridge tidak melempar, JS melempar). `inspectNode` menandai `safe = false` untuk semua itu →
  jalur JS (perilaku lama dipertahankan).
- Node tanpa `attrs` di-clone jadi `attrs: {}` sebelum ke bridge (JS memperlakukan undefined
  sama dengan kosong). Atribut non-string tetap memaksa jalur JS: encoder JS menghitungnya di
  list size tapi tidak menulis bytes-nya (quirk, dipertahankan).
- `test/encode-bridge-parity.test.js` — tabel kasus tepi + fuzz 300 node acak deterministik
  (jalur default == jalur JS).

## Fase 3 — decoder napi (dibatalkan, gate gagal)

- Port `decodeDecompressedBinaryNode` → `native/crates/baileys-core/src/wabinary.rs` + tabel token
  `tokens.rs` (dihasilkan dari `src/WABinary/constants.js`); binding napi `decodeBinaryNode`
  (`BinaryNodeJs` via `#[napi(object)]`, `IndexMap`, `Either3<String, Buffer, Vec<BinaryNodeJs>>`).
- Saat di-wire, `npm test` 250/250 lulus (paritas penuh).
- Bench `bench/workload.mjs`: decode native **33,1 µs/op** vs JS **15,5 µs/op** → 1,8× lebih lambat.
  Konversi objek lewat `#[napi(object)]` lebih mahal dari decoder JS V8. Hard gate (< 15,5 µs) gagal.
- Wiring `src/WABinary/decode.js` di-revert; decoder + tes Rust (`cargo test`: 7 lulus) tetap di crate
  sebagai referensi. Bridge `decodeNode + toJSON` juga kalah (39–64 µs vs JS 18,7 µs).
