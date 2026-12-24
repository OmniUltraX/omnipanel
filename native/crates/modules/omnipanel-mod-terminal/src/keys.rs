/// Keyboard input as reported by GPUI (`Keystroke`).
///
/// On Linux, `key` is usually the lowercase key cap (e.g. `"s"`). The character
/// that would have been typed, including Shift when the platform provided it,
/// is in `key_char` (e.g. `"S"` or `"!"`). IME composition is not handled here.
#[derive(Clone, Debug, Default, PartialEq, Eq)]
pub struct KeyInput<'a> {
    pub key: &'a str,
    pub key_char: Option<&'a str>,
    pub control: bool,
    pub alt: bool,
    pub shift: bool,
}

/// Map a key name + modifiers into PTY bytes.
pub fn encode_key(key: &str, control: bool, alt: bool, shift: bool) -> Option<Vec<u8>> {
    encode_keystroke(KeyInput {
        key,
        key_char: None,
        control,
        alt,
        shift,
    })
}

pub fn encode_keystroke(input: KeyInput<'_>) -> Option<Vec<u8>> {
    let key_l = input.key.to_ascii_lowercase();

    if let Some(bytes) = named_key(&key_l, input.shift) {
        return Some(prefix_alt(input.alt && is_single_char_named(&key_l), bytes));
    }

    if input.control {
        return encode_control(&key_l);
    }

    if let Some(text) = input.key_char.filter(|s| !s.is_empty()) {
        return Some(prefix_alt(input.alt, text.as_bytes().to_vec()));
    }

    if key_l.chars().count() == 1 {
        let text = if input.shift {
            apply_shift(&key_l)
        } else {
            key_l
        };
        return Some(prefix_alt(input.alt, text.into_bytes()));
    }

    None
}

/// Official 直通: Ctrl+V pastes (also the default shortcut Ctrl+Shift+V).
/// Linux Shift+Insert is the same paste action. Do not treat Ctrl+C as paste.
pub fn is_terminal_paste_key(
    key: &str,
    key_char: Option<&str>,
    control: bool,
    alt: bool,
    shift: bool,
) -> bool {
    if alt {
        return false;
    }
    let key_l = key.to_ascii_lowercase();
    let char_l = key_char.map(|s| s.to_ascii_lowercase());
    let is_v = key_l == "v" || char_l.as_deref() == Some("v");
    if control && is_v {
        return true;
    }
    if !control && shift && (key_l == "insert" || key_l == "ins") {
        return true;
    }
    false
}

fn is_single_char_named(key_l: &str) -> bool {
    key_l == "space"
}

fn prefix_alt(alt: bool, mut bytes: Vec<u8>) -> Vec<u8> {
    if alt {
        let mut out = vec![0x1b];
        out.append(&mut bytes);
        out
    } else {
        bytes
    }
}

fn named_key(key_l: &str, shift: bool) -> Option<Vec<u8>> {
    Some(match key_l {
        "enter" | "return" => b"\r".to_vec(),
        "backspace" => b"\x7f".to_vec(),
        "delete" => b"\x1b[3~".to_vec(),
        "tab" => {
            if shift {
                b"\x1b[Z".to_vec()
            } else {
                b"\t".to_vec()
            }
        }
        "escape" => b"\x1b".to_vec(),
        "up" => b"\x1b[A".to_vec(),
        "down" => b"\x1b[B".to_vec(),
        "right" => b"\x1b[C".to_vec(),
        "left" => b"\x1b[D".to_vec(),
        "home" => b"\x1b[H".to_vec(),
        "end" => b"\x1b[F".to_vec(),
        "pageup" => b"\x1b[5~".to_vec(),
        "pagedown" => b"\x1b[6~".to_vec(),
        "insert" | "ins" => b"\x1b[2~".to_vec(),
        "space" => b" ".to_vec(),
        _ => return None,
    })
}

fn encode_control(key_l: &str) -> Option<Vec<u8>> {
    if key_l == "space" {
        return Some(vec![0x00]);
    }
    let ch = key_l.chars().next()?;
    if key_l.len() == 1 && ch.is_ascii_alphabetic() {
        return Some(vec![(ch as u8) & 0x1f]);
    }
    None
}

/// Fallback when the platform did not provide `key_char`.
/// Letter case is layout-independent. Digit/punctuation mapping is the
/// common US physical-key layout and is only used as a last resort.
fn apply_shift(lower: &str) -> String {
    if lower.chars().count() == 1 {
        let c = lower.chars().next().unwrap();
        if c.is_ascii_lowercase() {
            return c.to_ascii_uppercase().to_string();
        }
    }
    let shifted = match lower {
        "1" => "!",
        "2" => "@",
        "3" => "#",
        "4" => "$",
        "5" => "%",
        "6" => "^",
        "7" => "&",
        "8" => "*",
        "9" => "(",
        "0" => ")",
        "-" => "_",
        "=" => "+",
        "[" => "{",
        "]" => "}",
        "\\" => "|",
        ";" => ":",
        "'" => "\"",
        "," => "<",
        "." => ">",
        "/" => "?",
        "`" => "~",
        _ => lower,
    };
    shifted.to_string()
}

#[cfg(test)]
mod tests {
    use super::{encode_key, encode_keystroke, KeyInput};

    fn bytes(input: KeyInput<'_>) -> Vec<u8> {
        encode_keystroke(input).expect("should encode")
    }

    #[test]
    fn lowercase_letter_and_q() {
        assert_eq!(encode_key("q", false, false, false), Some(b"q".to_vec()));
        assert_eq!(encode_key("Q", false, false, false), Some(b"q".to_vec()));
    }

    #[test]
    fn shift_letter_without_key_char() {
        assert_eq!(encode_key("m", false, false, true), Some(b"M".to_vec()));
        assert_eq!(encode_key("v", false, false, true), Some(b"V".to_vec()));
        assert_eq!(encode_key("p", false, false, true), Some(b"P".to_vec()));
    }

    #[test]
    fn key_char_wins_including_uppercase() {
        assert_eq!(
            bytes(KeyInput {
                key: "s",
                key_char: Some("S"),
                shift: true,
                ..KeyInput::default()
            }),
            b"S"
        );
        assert_eq!(
            bytes(KeyInput {
                key: "1",
                key_char: Some("!"),
                // Linux often clears shift once the symbol is in key_char.
                shift: false,
                ..KeyInput::default()
            }),
            b"!"
        );
    }

    #[test]
    fn ctrl_c_and_other_controls() {
        assert_eq!(encode_key("c", true, false, false), Some(vec![0x03]));
        assert_eq!(encode_key("C", true, false, false), Some(vec![0x03]));
        assert_eq!(encode_key("d", true, false, false), Some(vec![0x04]));
        // Shift should not change the control byte.
        assert_eq!(encode_key("c", true, false, true), Some(vec![0x03]));
        // key_char is ignored for control so we do not type "c".
        assert_eq!(
            bytes(KeyInput {
                key: "c",
                key_char: None,
                control: true,
                ..KeyInput::default()
            }),
            vec![0x03]
        );
    }

    #[test]
    fn enter_backspace_arrows() {
        assert_eq!(
            encode_key("enter", false, false, false),
            Some(b"\r".to_vec())
        );
        assert_eq!(
            encode_key("return", false, false, false),
            Some(b"\r".to_vec())
        );
        assert_eq!(
            encode_key("backspace", false, false, false),
            Some(b"\x7f".to_vec())
        );
        assert_eq!(
            encode_key("up", false, false, false),
            Some(b"\x1b[A".to_vec())
        );
        assert_eq!(
            encode_key("down", false, false, false),
            Some(b"\x1b[B".to_vec())
        );
        assert_eq!(
            encode_key("right", false, false, false),
            Some(b"\x1b[C".to_vec())
        );
        assert_eq!(
            encode_key("left", false, false, false),
            Some(b"\x1b[D".to_vec())
        );
    }

    #[test]
    fn tab_and_shift_tab() {
        assert_eq!(encode_key("tab", false, false, false), Some(b"\t".to_vec()));
        assert_eq!(
            encode_key("tab", false, false, true),
            Some(b"\x1b[Z".to_vec())
        );
    }

    #[test]
    fn paste_shortcuts_match_official_and_shift_insert() {
        use super::is_terminal_paste_key;
        assert!(is_terminal_paste_key("v", None, true, false, false));
        assert!(is_terminal_paste_key("v", Some("v"), true, false, true));
        assert!(is_terminal_paste_key("V", Some("V"), true, false, false));
        assert!(is_terminal_paste_key(
            "insert",
            Some("\u{2060}"),
            false,
            false,
            true
        ));
        assert!(!is_terminal_paste_key(
            "insert",
            Some("\u{2060}"),
            false,
            false,
            false
        ));
        assert!(!is_terminal_paste_key("c", None, true, false, false));
        assert!(!is_terminal_paste_key("c", None, true, false, true));
        assert!(!is_terminal_paste_key("v", None, false, false, true));
    }

    #[test]
    fn insert_without_shift_is_csi_and_ignores_word_joiner_key_char() {
        // Shift+Insert is intercepted as paste before encode. Bare Insert
        // must not fall through to key_char (the 094849 U+2060 failure).
        assert_eq!(
            encode_key("insert", false, false, false),
            Some(b"\x1b[2~".to_vec())
        );
        assert_eq!(
            bytes(KeyInput {
                key: "insert",
                key_char: Some("\u{2060}"),
                shift: false,
                ..KeyInput::default()
            }),
            b"\x1b[2~"
        );
        assert_eq!(encode_key("c", true, false, false), Some(vec![0x03]));
    }
}
