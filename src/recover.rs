use encoding_rs::{EncoderResult, WINDOWS_1252};

pub fn recover_double_encoded(s: &str) -> Option<String> {
    let mut bytes = Vec::with_capacity(s.len());
    for ch in s.chars() {
        let code = ch as u32;
        if code <= 0xFF {
            bytes.push(code as u8);
        } else if let Some(b) = win1252_byte(ch) {
            bytes.push(b);
        } else {
            return None;
        }
    }

    let recovered = std::str::from_utf8(&bytes).ok()?.to_string();
    if recovered == s || recovered.is_ascii() {
        return None;
    }
    Some(recovered)
}

fn win1252_byte(ch: char) -> Option<u8> {
    let mut in_buf = [0u8; 4];
    let src = ch.encode_utf8(&mut in_buf);
    let mut out = [0u8; 4];
    let (result, _read, written) = WINDOWS_1252
        .new_encoder()
        .encode_from_utf8_without_replacement(src, &mut out, true);
    match result {
        EncoderResult::InputEmpty if written == 1 => Some(out[0]),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn recovers_japanese_mojibake() {
        let mojibake = "\u{00E3}\u{0081}\u{0082}\u{00E3}\u{0081}\u{0084}";
        let recovered = recover_double_encoded(mojibake).expect("should recover");
        assert_eq!(recovered, "あい");
    }

    #[test]
    fn returns_none_for_ascii() {
        assert!(recover_double_encoded("hello").is_none());
    }

    #[test]
    fn returns_none_for_correct_japanese() {
        assert!(recover_double_encoded("こんにちは").is_none());
    }
}
