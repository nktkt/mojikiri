use std::fmt::Write as _;
use std::path::{Path, PathBuf};

use anyhow::{Context, Result};
use encoding_rs::{Encoding, WINDOWS_1252};
use unicode_normalization::UnicodeNormalization;
use walkdir::WalkDir;

use crate::NormalizationForm;

const REPLACEMENT_CHAR: char = '\u{FFFD}';

/// Try to recover a filename whose CP932 (or similar) bytes were misread as Latin-1/Windows-1252.
/// Returns Some(fixed) only if the recovery produced no replacement characters and changed the string.
fn try_mojibake_recovery(name: &str, from: &'static Encoding) -> Option<String> {
    // Re-encode the (mis-decoded) string back to its original byte form via WINDOWS_1252,
    // then decode those bytes with the user-supplied encoding.
    let (bytes, _, had_unmappable) = WINDOWS_1252.encode(name);
    if had_unmappable {
        return None;
    }
    let (decoded, _, had_errors) = from.decode(&bytes);
    if had_errors {
        return None;
    }
    if decoded.contains(REPLACEMENT_CHAR) {
        return None;
    }
    if decoded == name {
        return None;
    }
    Some(decoded.into_owned())
}

fn is_same_file(a: &Path, b: &Path) -> bool {
    let (am, bm) = match (std::fs::metadata(a), std::fs::metadata(b)) {
        (Ok(am), Ok(bm)) => (am, bm),
        _ => return false,
    };
    #[cfg(unix)]
    {
        use std::os::unix::fs::MetadataExt;
        am.dev() == bm.dev() && am.ino() == bm.ino()
    }
    #[cfg(not(unix))]
    {
        let _ = (am, bm);
        false
    }
}

fn two_step_rename(old: &Path, new: &Path) -> std::io::Result<()> {
    let parent = old.parent().unwrap_or_else(|| Path::new("."));
    let mut tmp = parent.join(format!(".mojikiri-tmp-{}", std::process::id()));
    let mut counter: u32 = 0;
    while tmp.exists() {
        counter += 1;
        tmp = parent.join(format!(".mojikiri-tmp-{}-{counter}", std::process::id()));
    }
    std::fs::rename(old, &tmp)?;
    if let Err(e) = std::fs::rename(&tmp, new) {
        let _ = std::fs::rename(&tmp, old);
        return Err(e);
    }
    Ok(())
}

fn normalize(name: &str, form: NormalizationForm) -> String {
    match form {
        NormalizationForm::Nfc => name.nfc().collect(),
        NormalizationForm::Nfd => name.nfd().collect(),
    }
}

pub fn fix_names(
    root: &Path,
    form: NormalizationForm,
    from: Option<&str>,
    dry_run: bool,
) -> Result<String> {
    let from_enc = match from {
        Some(label) => Some(
            crate::resolve_encoding(label)
                .with_context(|| format!("unknown encoding label: {label}"))?,
        ),
        None => None,
    };

    let mut scanned: usize = 0;
    let mut planned: Vec<(PathBuf, PathBuf)> = Vec::new();
    let mut skipped: Vec<String> = Vec::new();

    // contents_first so children get renamed before their parents.
    for entry in WalkDir::new(root).contents_first(true).into_iter() {
        let entry = match entry {
            Ok(e) => e,
            Err(err) => {
                skipped.push(format!("walk error: {err}"));
                continue;
            }
        };

        // Skip the root itself; only rename its contents.
        if entry.path() == root {
            continue;
        }

        scanned += 1;

        let original = match entry.file_name().to_str() {
            Some(s) => s,
            None => {
                skipped.push(format!(
                    "non-UTF-8 filename, skipped: {}",
                    entry.path().display()
                ));
                continue;
            }
        };

        let mut candidate = original.to_string();
        if let Some(enc) = from_enc {
            if let Some(fixed) = try_mojibake_recovery(&candidate, enc) {
                candidate = fixed;
            }
        }
        let corrected = normalize(&candidate, form);

        if corrected == original {
            continue;
        }

        let parent = match entry.path().parent() {
            Some(p) => p,
            None => {
                skipped.push(format!("no parent for {}", entry.path().display()));
                continue;
            }
        };
        let new_path = parent.join(&corrected);
        planned.push((entry.path().to_path_buf(), new_path));
    }

    let mut applied: usize = 0;
    if !dry_run {
        for (old, new) in &planned {
            if new.exists() {
                // On case/normalization-insensitive filesystems (macOS APFS, Windows NTFS),
                // dest "exists" because it's the same file as source under a different byte form.
                // Use a temp-name two-step rename to actually update the on-disk bytes.
                if is_same_file(old, new) {
                    match two_step_rename(old, new) {
                        Ok(()) => applied += 1,
                        Err(e) => skipped.push(format!(
                            "rename failed ({}): {} -> {}",
                            e,
                            old.display(),
                            new.display()
                        )),
                    }
                } else {
                    skipped.push(format!(
                        "destination exists, skipped: {} -> {}",
                        old.display(),
                        new.display()
                    ));
                }
                continue;
            }
            match std::fs::rename(old, new) {
                Ok(()) => applied += 1,
                Err(e) => skipped.push(format!(
                    "rename failed ({}): {} -> {}",
                    e,
                    old.display(),
                    new.display()
                )),
            }
        }
    }

    let mut report = String::new();
    writeln!(report, "scanned: {scanned}").ok();
    writeln!(report, "planned renames: {}", planned.len()).ok();
    writeln!(report, "applied renames: {applied}").ok();
    writeln!(report, "dry_run: {dry_run}").ok();
    writeln!(report, "skipped: {}", skipped.len()).ok();
    for s in &skipped {
        writeln!(report, "  - {s}").ok();
    }
    writeln!(report, "samples (up to 20):").ok();
    for (old, new) in planned.iter().take(20) {
        let old_rel = old.strip_prefix(root).unwrap_or(old);
        let new_rel = new.strip_prefix(root).unwrap_or(new);
        writeln!(report, "  {} -> {}", old_rel.display(), new_rel.display()).ok();
    }

    Ok(report)
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tempfile::tempdir;

    #[test]
    fn nfd_filename_is_renamed_to_nfc() {
        let dir = tempdir().unwrap();
        // "が" decomposed: か (U+304B) + combining dakuten (U+3099)
        let nfd_name = "\u{304B}\u{3099}";
        let nfc_name = "\u{304C}";

        let nfd_path = dir.path().join(nfd_name);
        fs::write(&nfd_path, b"hello").unwrap();

        // Some filesystems silently normalize on write; if so, skip the assertion path.
        let report = fix_names(dir.path(), NormalizationForm::Nfc, None, false).unwrap();
        assert!(report.contains("dry_run: false"));

        let nfc_path = dir.path().join(nfc_name);
        assert!(
            nfc_path.exists(),
            "expected NFC name to exist after fix; report:\n{report}"
        );
    }
}
