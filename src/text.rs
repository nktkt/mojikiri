use std::fs;
use std::path::Path;

use anyhow::{Context, Result};

use crate::detect;
use crate::recover;

pub fn fix_file(
    input: &Path,
    output: Option<&Path>,
    from: Option<&str>,
    recover: bool,
    dry_run: bool,
) -> Result<String> {
    let bytes = fs::read(input)
        .with_context(|| format!("failed to read {}", input.display()))?;

    let encoding = match from {
        Some(label) => crate::resolve_encoding(label)
            .with_context(|| format!("unknown encoding label: {label}"))?,
        None => detect::detect_encoding(&bytes),
    };

    let (decoded, _used_enc, had_decode_errors) = encoding.decode(&bytes);
    let mut text = decoded.into_owned();
    let mut recovery_applied = false;

    if recover {
        if let Some(recovered) = recover::recover_double_encoded(&text) {
            if japanese_score(&recovered) > japanese_score(&text) {
                text = recovered;
                recovery_applied = true;
            }
        }
    }

    let dest = output.unwrap_or(input);
    let dest_label = if dry_run {
        "(dry-run)".to_string()
    } else {
        dest.display().to_string()
    };

    if !dry_run {
        fs::write(dest, text.as_bytes())
            .with_context(|| format!("failed to write {}", dest.display()))?;
    }

    let mut report = String::new();
    report.push_str(&format!("input:           {}\n", input.display()));
    report.push_str(&format!("source encoding: {}\n", encoding.name()));
    report.push_str(&format!("byte count:      {}\n", bytes.len()));
    report.push_str(&format!("char count:      {}\n", text.chars().count()));
    report.push_str(&format!(
        "decode errors:   {}\n",
        if had_decode_errors { "yes" } else { "no" }
    ));
    report.push_str(&format!(
        "recovery:        {}\n",
        if recovery_applied { "applied" } else { "not applied" }
    ));
    report.push_str(&format!("destination:     {}", dest_label));
    Ok(report)
}

pub fn detect_file(input: &Path) -> Result<String> {
    let bytes = fs::read(input)
        .with_context(|| format!("failed to read {}", input.display()))?;

    let (bom_enc, body) = detect::strip_bom(&bytes);
    let had_bom = body.len() != bytes.len();
    let (encoding, source) = if had_bom {
        (bom_enc, "BOM")
    } else {
        (detect::detect_encoding(&bytes), "heuristic")
    };

    let (decoded, _, _) = encoding.decode(&bytes);
    let preview: String = decoded.chars().take(200).collect();

    let mut report = String::new();
    report.push_str(&format!("input:        {}\n", input.display()));
    report.push_str(&format!("encoding:     {}\n", encoding.name()));
    report.push_str(&format!("confidence:   {}\n", source));
    report.push_str(&format!("file size:    {} bytes\n", bytes.len()));
    report.push_str(&format!("preview:      {}", preview));
    Ok(report)
}

fn japanese_score(s: &str) -> usize {
    s.chars()
        .filter(|c| {
            let cp = *c as u32;
            // CJK Unified Ideographs
            (0x4E00..=0x9FFF).contains(&cp)
                // Hiragana
                || (0x3040..=0x309F).contains(&cp)
                // Katakana
                || (0x30A0..=0x30FF).contains(&cp)
        })
        .count()
}
