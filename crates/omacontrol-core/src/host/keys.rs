//! Key names shared by the phone and the host.
//!
//! The phone sends names ("a", "F5", "page_up") so a frame of reference is never sent over the
//! wire; the host maps them to Linux `input-event-codes.h` values. Unknown names are an error,
//! never a silent no-op, so a missing mapping shows up as a message instead of a dead key.

/// The Linux key code for a key name, or `None` when the host does not know that name.
pub fn keycode(name: &str) -> Option<u16> {
    let normalized = name.trim().to_ascii_lowercase();
    let code = match normalized.as_str() {
        "enter" | "return" => 28,
        "esc" | "escape" => 1,
        "backspace" => 14,
        "tab" => 15,
        "space" => 57,
        "minus" | "-" => 12,
        "equal" | "=" => 13,
        "leftbrace" | "[" => 26,
        "rightbrace" | "]" => 27,
        "backslash" | "\\" => 43,
        "semicolon" | ";" => 39,
        "apostrophe" | "'" => 40,
        "grave" | "`" => 41,
        "comma" | "," => 51,
        "dot" | "." => 52,
        "slash" | "/" => 53,
        "capslock" => 58,
        "f1" => 59,
        "f2" => 60,
        "f3" => 61,
        "f4" => 62,
        "f5" => 63,
        "f6" => 64,
        "f7" => 65,
        "f8" => 66,
        "f9" => 67,
        "f10" => 68,
        "f11" => 87,
        "f12" => 88,
        "home" => 102,
        "up" | "arrow_up" => 103,
        "page_up" | "pageup" | "prior" => 104,
        "left" | "arrow_left" => 105,
        "right" | "arrow_right" => 106,
        "end" => 107,
        "down" | "arrow_down" => 108,
        "page_down" | "pagedown" | "next" => 109,
        "insert" => 110,
        "delete" | "del" => 111,
        "leftctrl" | "ctrl" | "control" => 29,
        "leftshift" | "shift" => 42,
        "leftalt" | "alt" => 56,
        "leftmeta" | "meta" | "super" | "mod4" => 125,
        "rightctrl" => 97,
        "rightshift" => 54,
        "rightalt" | "altgr" => 100,
        "rightmeta" => 126,
        "menu" => 139,
        "printscreen" => 99,
        "pause" => 119,
        "numlock" => 69,
        "kpenter" => 96,
        "kpplus" => 78,
        "kpminus" => 74,
        "kpasterisk" => 55,
        "kpslash" => 98,
        _ => {
            let mut chars = normalized.chars();
            let first = chars.next()?;
            if first.is_ascii_alphabetic() && chars.next().is_none() {
                linux_letter_code(first.to_ascii_lowercase())
            } else if first.is_ascii_digit() && chars.next().is_none() {
                // KEY_1 is 2, and KEY_0 is 11 (the row wraps).
                if first == '0' {
                    11
                } else {
                    2 + (first as u16 - '1' as u16)
                }
            } else {
                return None;
            }
        }
    };
    Some(code)
}

/// The Linux key code for a lowercase letter, from `input-event-codes.h`. The codes follow
/// the QWERTY keyboard's scan order, not the alphabet: KEY_A is 30, KEY_B is 48, KEY_Q is 16.
fn linux_letter_code(letter: char) -> u16 {
    match letter {
        'a' => 30,
        'b' => 48,
        'c' => 46,
        'd' => 32,
        'e' => 18,
        'f' => 33,
        'g' => 34,
        'h' => 35,
        'i' => 23,
        'j' => 36,
        'k' => 37,
        'l' => 38,
        'm' => 50,
        'n' => 49,
        'o' => 24,
        'p' => 25,
        'q' => 16,
        'r' => 19,
        's' => 31,
        't' => 20,
        'u' => 22,
        'v' => 47,
        'w' => 17,
        'x' => 45,
        'y' => 21,
        'z' => 44,
        _ => 0,
    }
}

/// The name the phone should use for a Linux key code, when the host reports one back.
pub fn key_name(code: u16) -> Option<String> {
    let name = match code {
        28 => "enter",
        1 => "esc",
        14 => "backspace",
        15 => "tab",
        57 => "space",
        103 => "up",
        108 => "down",
        105 => "left",
        106 => "right",
        102 => "home",
        107 => "end",
        104 => "page_up",
        109 => "page_down",
        110 => "insert",
        111 => "delete",
        29 => "leftctrl",
        42 => "leftshift",
        56 => "leftalt",
        125 => "leftmeta",
        59..=68 | 87 | 88 => return Some(format!("f{}", code - 58)),
        2..=11 => {
            let digit = if code == 11 {
                '0'
            } else {
                (b'1' + (code - 2) as u8) as char
            };
            return Some(digit.to_string());
        }
        _ => return linux_letter_name(code),
    };
    Some(name.to_string())
}

/// The lowercase letter for a Linux key code, the inverse of [`linux_letter_code`].
fn linux_letter_name(code: u16) -> Option<String> {
    const CODES: [(u16, char); 26] = [
        (16, 'q'),
        (17, 'w'),
        (18, 'e'),
        (19, 'r'),
        (20, 't'),
        (21, 'y'),
        (22, 'u'),
        (23, 'i'),
        (24, 'o'),
        (25, 'p'),
        (30, 'a'),
        (31, 's'),
        (32, 'd'),
        (33, 'f'),
        (34, 'g'),
        (35, 'h'),
        (36, 'j'),
        (37, 'k'),
        (38, 'l'),
        (44, 'z'),
        (45, 'x'),
        (46, 'c'),
        (47, 'v'),
        (48, 'b'),
        (49, 'n'),
        (50, 'm'),
    ];
    CODES
        .iter()
        .find(|(known, _)| *known == code)
        .map(|(_, letter)| letter.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn letters_and_digits_round_trip() {
        for name in ["a", "z", "A", "Z"] {
            let code = keycode(name).unwrap();
            assert_eq!(
                key_name(code).as_deref(),
                Some(name.to_ascii_lowercase().as_str())
            );
        }
        for name in ["0", "1", "9"] {
            let code = keycode(name).unwrap();
            assert_eq!(key_name(code).as_deref(), Some(name));
        }
    }

    #[test]
    fn named_keys_map_to_linux_codes() {
        assert_eq!(keycode("enter"), Some(28));
        assert_eq!(keycode("Page_Up"), Some(104));
        assert_eq!(keycode("super"), Some(125));
        assert_eq!(keycode("f12"), Some(88));
        assert_eq!(keycode("nope"), None);
        assert_eq!(keycode("ab"), None);
    }

    #[test]
    fn modifiers_and_navigation_survive_the_wire() {
        for name in [
            "leftctrl",
            "leftshift",
            "leftalt",
            "leftmeta",
            "up",
            "down",
            "page_up",
            "page_down",
            "home",
            "end",
            "delete",
        ] {
            let code = keycode(name).unwrap();
            assert_eq!(key_name(code).as_deref(), Some(name), "{name}");
        }
    }
}
