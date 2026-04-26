# mojikiri

Cross-platform mojibake (文字化け) fixer written in Rust.

`mojikiri` repairs garbled Japanese text and filenames that result from encoding mismatches between operating systems and software versions. It handles three common cases in one binary:

1. **Text files** with the wrong encoding (Shift_JIS / CP932 / EUC-JP / ISO-2022-JP / UTF-16) — convert to UTF-8.
2. **ZIP archives** whose filenames were stored in CP932 without the UTF-8 flag (legacy Windows ZIPs) — re-encode to UTF-8.
3. **Filesystem names** in NFD form (legacy macOS HFS+) — normalize to NFC, optionally fixing mojibake at the same time.

## Installation

```bash
cargo install --git https://github.com/nktkt/mojikiri
```

Or build from source:

```bash
git clone https://github.com/nktkt/mojikiri
cd mojikiri
cargo build --release
# binary at target/release/mojikiri
```

## Usage

### Detect a file's encoding

```bash
mojikiri detect path/to/file.txt
```

### Fix a text file (auto-detect → UTF-8)

```bash
mojikiri fix path/to/file.txt                 # overwrites in place
mojikiri fix path/to/file.txt -o fixed.txt    # writes to a new file
mojikiri fix path/to/file.txt --from cp932    # force source encoding
mojikiri fix path/to/file.txt --recover       # also try double-encoded UTF-8 recovery
mojikiri fix path/to/file.txt --dry-run       # show what would change
```

### Repair filenames inside a ZIP

```bash
mojikiri fix-zip legacy.zip -o fixed.zip               # default --from cp932
mojikiri fix-zip legacy.zip -o fixed.zip --from euc-jp
mojikiri fix-zip legacy.zip -o fixed.zip --dry-run
```

### Normalize / repair filenames in a directory tree

```bash
mojikiri fix-names ./mydir --normalize nfc          # NFD → NFC (macOS legacy)
mojikiri fix-names ./mydir --normalize nfd          # NFC → NFD
mojikiri fix-names ./mydir --from cp932             # also fix mojibake names
mojikiri fix-names ./mydir --dry-run
```

## Encoding labels

`mojikiri` accepts the standard [WHATWG encoding labels](https://encoding.spec.whatwg.org/#names-and-labels) plus a few common aliases that the WHATWG spec rejects:

| You can write | Resolved as |
|---|---|
| `cp932`, `ms932`, `windows-31j`, `mskanji` | `shift_jis` |
| `cp936` | `gbk` |
| `cp949`, `uhc` | `euc-kr` |
| `cp950` | `big5` |
| `cp1252` | `windows-1252` |
| `cp65001` | `utf-8` |

## How it works

- **Encoding detection** uses [`chardetng`](https://crates.io/crates/chardetng), the same detector Firefox ships. UTF-8/UTF-16 BOMs short-circuit the heuristic.
- **Encoding conversion** uses [`encoding_rs`](https://crates.io/crates/encoding_rs), Mozilla's spec-compliant encoder/decoder.
- **Double-encoded recovery** reverses the classic "UTF-8 bytes interpreted as Latin-1, then re-encoded as UTF-8" mojibake (e.g. `ã\x81\x82` → `あ`).
- **ZIP repair** reads each entry's raw filename bytes via the [`zip`](https://crates.io/crates/zip) crate, re-decodes them with the chosen encoding, and writes a new archive with the UTF-8 flag set.
- **NFD ↔ NFC** uses [`unicode-normalization`](https://crates.io/crates/unicode-normalization). On case/normalization-insensitive filesystems (APFS, NTFS) where the destination path appears to "already exist," `mojikiri` performs a temp-name two-step rename so the on-disk bytes actually change.

## Limits

Mojibake cannot always be undone perfectly:

- Encoding detection is heuristic. Very short inputs or byte sequences valid in multiple encodings may be guessed wrong — use `--from` to override.
- Information lost to replacement characters (`?`, `〓`, `U+FFFD`) cannot be recovered.
- Multi-step or nested mojibake may need multiple passes.

## License

MIT
