use std::fs::File;
use std::io;
use std::path::Path;

use anyhow::{Context, Result};
use zip::read::HasZipMetadata;
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

pub fn fix_zip(input: &Path, output: &Path, from: &str, dry_run: bool) -> Result<String> {
    let encoding = crate::resolve_encoding(from)
        .ok_or_else(|| anyhow::anyhow!("unknown encoding: {from}"))?;

    let in_file = File::open(input)
        .with_context(|| format!("opening input zip {}", input.display()))?;
    let mut archive = ZipArchive::new(in_file)
        .with_context(|| format!("reading zip archive {}", input.display()))?;

    let total = archive.len();

    let mut plan: Vec<(String, String, bool)> = Vec::with_capacity(total);
    for i in 0..total {
        let entry = archive.by_index(i)
            .with_context(|| format!("reading entry #{i}"))?;
        let raw = entry.name_raw().to_vec();
        let already_utf8 = entry.get_metadata().is_utf8;
        let original = entry.name().to_string();
        let corrected = if already_utf8 {
            original.clone()
        } else {
            let (decoded, _enc, _had_errors) = encoding.decode(&raw);
            decoded.into_owned()
        };
        let renamed = corrected != original;
        plan.push((original, corrected, renamed));
    }

    let renamed_count = plan.iter().filter(|(_, _, r)| *r).count();

    if !dry_run {
        let out_file = File::create(output)
            .with_context(|| format!("creating output zip {}", output.display()))?;
        let mut writer = ZipWriter::new(out_file);

        for i in 0..total {
            let mut entry = archive.by_index(i)
                .with_context(|| format!("re-reading entry #{i}"))?;
            let new_name = plan[i].1.clone();

            let mut options = SimpleFileOptions::default()
                .compression_method(entry.compression());
            if let Some(t) = entry.last_modified() {
                options = options.last_modified_time(t);
            }
            if let Some(mode) = entry.unix_mode() {
                options = options.unix_permissions(mode);
            }

            let is_dir = new_name.ends_with('/') || new_name.ends_with('\\') || entry.is_dir();
            if is_dir {
                let dir_name = new_name.trim_end_matches(['/', '\\']).to_string();
                writer.add_directory(dir_name, options)
                    .with_context(|| format!("adding directory {}", plan[i].1))?;
            } else {
                writer.start_file(new_name.clone(), options)
                    .with_context(|| format!("starting file {new_name}"))?;
                io::copy(&mut entry, &mut writer)
                    .with_context(|| format!("copying contents of {new_name}"))?;
            }
        }

        writer.finish()
            .with_context(|| format!("finishing output zip {}", output.display()))?;
    }

    let mut report = String::new();
    report.push_str(&format!("total entries: {total}\n"));
    report.push_str(&format!("renamed: {renamed_count}\n"));
    report.push_str(&format!("dry_run: {dry_run}\n"));
    report.push_str("samples:\n");
    let mut shown = 0;
    for (old, new, renamed) in &plan {
        if !renamed {
            continue;
        }
        if shown >= 10 {
            break;
        }
        report.push_str(&format!("  {old} -> {new}\n"));
        shown += 1;
    }
    if shown == 0 {
        report.push_str("  (no renames)\n");
    }

    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::{Read, Write};
    use zip::write::SimpleFileOptions;

    // Build a zip in memory whose central directory and local header carry CP932 bytes
    // for the filename, with the UTF-8 flag (bit 11) NOT set. The zip 2.x writer auto-sets
    // bit 11 only when the provided String happens to be valid UTF-8 AND non-ASCII; if we
    // hand it a String built from CP932 bytes via from_utf8_lossy it becomes valid UTF-8
    // (with replacement chars) and the flag still gets set. To avoid that, we pass a
    // String containing the raw CP932 bytes interpreted as Latin-1 — every byte is a valid
    // codepoint <256 so it round-trips through encode_latin1 only if we use Latin-1 encoding
    // when reading. Easier: build the zip bytes manually.
    //
    // We construct a minimal zip with one stored entry whose filename bytes are
    // 0x83 0x65 0x83 0x58 0x83 0x67 ("テスト" in CP932) and contents "hello".
    fn build_cp932_zip() -> Vec<u8> {
        // CP932 bytes for "テスト"
        let name: &[u8] = &[0x83, 0x65, 0x83, 0x58, 0x83, 0x67];
        let content: &[u8] = b"hello";
        let crc = {
            let mut c: u32 = 0xFFFFFFFF;
            for &b in content {
                c ^= b as u32;
                for _ in 0..8 {
                    c = if c & 1 != 0 { (c >> 1) ^ 0xEDB88320 } else { c >> 1 };
                }
            }
            !c
        };

        let mut buf: Vec<u8> = Vec::new();

        // Local file header
        let lfh_offset = buf.len() as u32;
        buf.extend_from_slice(&0x04034b50u32.to_le_bytes()); // signature
        buf.extend_from_slice(&20u16.to_le_bytes());          // version needed
        buf.extend_from_slice(&0u16.to_le_bytes());           // general purpose bit flag (no UTF-8 flag)
        buf.extend_from_slice(&0u16.to_le_bytes());           // compression: stored
        buf.extend_from_slice(&0u16.to_le_bytes());           // mod time
        buf.extend_from_slice(&0u16.to_le_bytes());           // mod date
        buf.extend_from_slice(&crc.to_le_bytes());            // crc32
        buf.extend_from_slice(&(content.len() as u32).to_le_bytes()); // compressed size
        buf.extend_from_slice(&(content.len() as u32).to_le_bytes()); // uncompressed size
        buf.extend_from_slice(&(name.len() as u16).to_le_bytes());    // filename length
        buf.extend_from_slice(&0u16.to_le_bytes());           // extra field length
        buf.extend_from_slice(name);
        buf.extend_from_slice(content);

        // Central directory header
        let cd_offset = buf.len() as u32;
        buf.extend_from_slice(&0x02014b50u32.to_le_bytes()); // signature
        buf.extend_from_slice(&20u16.to_le_bytes());          // version made by
        buf.extend_from_slice(&20u16.to_le_bytes());          // version needed
        buf.extend_from_slice(&0u16.to_le_bytes());           // general purpose bit flag
        buf.extend_from_slice(&0u16.to_le_bytes());           // compression
        buf.extend_from_slice(&0u16.to_le_bytes());           // mod time
        buf.extend_from_slice(&0u16.to_le_bytes());           // mod date
        buf.extend_from_slice(&crc.to_le_bytes());
        buf.extend_from_slice(&(content.len() as u32).to_le_bytes());
        buf.extend_from_slice(&(content.len() as u32).to_le_bytes());
        buf.extend_from_slice(&(name.len() as u16).to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes()); // extra
        buf.extend_from_slice(&0u16.to_le_bytes()); // comment
        buf.extend_from_slice(&0u16.to_le_bytes()); // disk number
        buf.extend_from_slice(&0u16.to_le_bytes()); // internal attrs
        buf.extend_from_slice(&0u32.to_le_bytes()); // external attrs
        buf.extend_from_slice(&lfh_offset.to_le_bytes());
        buf.extend_from_slice(name);

        let cd_size = buf.len() as u32 - cd_offset;

        // EOCD
        buf.extend_from_slice(&0x06054b50u32.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes()); // disk
        buf.extend_from_slice(&0u16.to_le_bytes()); // disk with cd
        buf.extend_from_slice(&1u16.to_le_bytes()); // entries on this disk
        buf.extend_from_slice(&1u16.to_le_bytes()); // total entries
        buf.extend_from_slice(&cd_size.to_le_bytes());
        buf.extend_from_slice(&cd_offset.to_le_bytes());
        buf.extend_from_slice(&0u16.to_le_bytes()); // comment length

        buf
    }

    #[test]
    fn fix_zip_recodes_cp932_filename() -> Result<()> {
        let zip_bytes = build_cp932_zip();
        let dir = tempfile::tempdir()?;
        let in_path = dir.path().join("in.zip");
        let out_path = dir.path().join("out.zip");
        {
            let mut f = File::create(&in_path)?;
            f.write_all(&zip_bytes)?;
        }

        let report = fix_zip(&in_path, &out_path, "shift_jis", false)?;
        assert!(report.contains("renamed: 1"), "report was: {report}");

        // Verify output zip has the UTF-8 name "テスト"
        let f = File::open(&out_path)?;
        let mut out = ZipArchive::new(f)?;
        assert_eq!(out.len(), 1);
        let mut e = out.by_index(0)?;
        assert_eq!(e.name(), "テスト");
        let mut s = String::new();
        e.read_to_string(&mut s)?;
        assert_eq!(s, "hello");
        Ok(())
    }

    #[test]
    fn fix_zip_dry_run_does_not_write_output() -> Result<()> {
        let zip_bytes = build_cp932_zip();
        let dir = tempfile::tempdir()?;
        let in_path = dir.path().join("in.zip");
        let out_path = dir.path().join("out.zip");
        {
            let mut f = File::create(&in_path)?;
            f.write_all(&zip_bytes)?;
        }

        let report = fix_zip(&in_path, &out_path, "shift_jis", true)?;
        assert!(report.contains("dry_run: true"));
        assert!(!out_path.exists());
        Ok(())
    }

    #[test]
    fn fix_zip_passes_through_utf8_named_entries() -> Result<()> {
        let dir = tempfile::tempdir()?;
        let in_path = dir.path().join("in.zip");
        let out_path = dir.path().join("out.zip");
        {
            let f = File::create(&in_path)?;
            let mut w = ZipWriter::new(f);
            w.start_file("テスト.txt", SimpleFileOptions::default())?;
            w.write_all(b"world")?;
            w.finish()?;
        }
        let report = fix_zip(&in_path, &out_path, "shift_jis", false)?;
        assert!(report.contains("renamed: 0"), "report was: {report}");
        let f = File::open(&out_path)?;
        let mut out = ZipArchive::new(f)?;
        assert_eq!(out.by_index(0)?.name(), "テスト.txt");
        Ok(())
    }

    #[test]
    fn fix_zip_unknown_encoding_errors() {
        let dir = tempfile::tempdir().unwrap();
        let in_path = dir.path().join("in.zip");
        let out_path = dir.path().join("out.zip");
        std::fs::write(&in_path, build_cp932_zip()).unwrap();
        let err = fix_zip(&in_path, &out_path, "definitely-not-an-encoding", true).unwrap_err();
        assert!(err.to_string().contains("unknown encoding"));
    }
}
