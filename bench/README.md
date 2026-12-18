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
