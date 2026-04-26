use chardetng::EncodingDetector;
use encoding_rs::{Encoding, UTF_16BE, UTF_16LE, UTF_8};

const BOM_UTF8: [u8; 3] = [0xEF, 0xBB, 0xBF];
const BOM_UTF16LE: [u8; 2] = [0xFF, 0xFE];
const BOM_UTF16BE: [u8; 2] = [0xFE, 0xFF];

fn bom_encoding(bytes: &[u8]) -> Option<&'static Encoding> {
    if bytes.starts_with(&BOM_UTF8) {
        Some(UTF_8)
    } else if bytes.starts_with(&BOM_UTF16LE) {
        Some(UTF_16LE)
    } else if bytes.starts_with(&BOM_UTF16BE) {
        Some(UTF_16BE)
    } else {
        None
    }
}

pub fn detect_encoding(bytes: &[u8]) -> &'static Encoding {
    if let Some(enc) = bom_encoding(bytes) {
        return enc;
    }
    let mut detector = EncodingDetector::new();
    detector.feed(bytes, true);
    detector.guess(None, true)
}

pub fn strip_bom(bytes: &[u8]) -> (&'static Encoding, &[u8]) {
    if bytes.starts_with(&BOM_UTF8) {
        (UTF_8, &bytes[BOM_UTF8.len()..])
    } else if bytes.starts_with(&BOM_UTF16LE) {
        (UTF_16LE, &bytes[BOM_UTF16LE.len()..])
    } else if bytes.starts_with(&BOM_UTF16BE) {
        (UTF_16BE, &bytes[BOM_UTF16BE.len()..])
    } else {
        (UTF_8, bytes)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn detects_utf8_bom() {
        let bytes = b"\xEF\xBB\xBFhello";
        assert_eq!(detect_encoding(bytes), UTF_8);
    }

    #[test]
    fn detects_utf16le_bom() {
        let bytes = b"\xFF\xFEh\x00i\x00";
        assert_eq!(detect_encoding(bytes), UTF_16LE);
    }

    #[test]
    fn detects_utf16be_bom() {
        let bytes = b"\xFE\xFF\x00h\x00i";
        assert_eq!(detect_encoding(bytes), UTF_16BE);
    }

    #[test]
    fn strip_bom_utf8() {
        let bytes = b"\xEF\xBB\xBFhello";
        let (enc, rest) = strip_bom(bytes);
        assert_eq!(enc, UTF_8);
        assert_eq!(rest, b"hello");
    }

    #[test]
    fn strip_bom_none() {
        let bytes = b"hello";
        let (_, rest) = strip_bom(bytes);
        assert_eq!(rest, b"hello");
    }
}
