pub mod detect;
pub mod text;
pub mod recover;
pub mod archive;
pub mod filename;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum NormalizationForm {
    Nfc,
    Nfd,
}

/// Resolve an encoding label, accepting common aliases that WHATWG's
/// `Encoding::for_label` rejects (notably `cp932`, `ms932`, `windows-31j`).
pub fn resolve_encoding(label: &str) -> Option<&'static encoding_rs::Encoding> {
    let canonical = match label.trim().to_ascii_lowercase().as_str() {
        "cp932" | "ms932" | "windows-31j" | "mskanji" => "shift_jis",
        "cp936" => "gbk",
        "cp949" | "uhc" => "euc-kr",
        "cp950" => "big5",
        "cp1252" => "windows-1252",
        "cp65001" => "utf-8",
        other => return encoding_rs::Encoding::for_label(other.as_bytes()),
    };
    encoding_rs::Encoding::for_label(canonical.as_bytes())
}

#[cfg(test)]
mod tests {
    use super::resolve_encoding;

    #[test]
    fn resolves_cp932_to_shift_jis() {
        assert_eq!(resolve_encoding("cp932"), Some(encoding_rs::SHIFT_JIS));
        assert_eq!(resolve_encoding("CP932"), Some(encoding_rs::SHIFT_JIS));
        assert_eq!(resolve_encoding("windows-31j"), Some(encoding_rs::SHIFT_JIS));
    }

    #[test]
    fn passes_through_whatwg_labels() {
        assert_eq!(resolve_encoding("shift_jis"), Some(encoding_rs::SHIFT_JIS));
        assert_eq!(resolve_encoding("euc-jp"), Some(encoding_rs::EUC_JP));
        assert_eq!(resolve_encoding("utf-8"), Some(encoding_rs::UTF_8));
    }

    #[test]
    fn rejects_unknown_label() {
        assert!(resolve_encoding("not-an-encoding").is_none());
    }
}
