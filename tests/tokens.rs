//! What section 4 of the RFC says of a token: an array index, its value, and `-`.

use ltr8_jsonpointer::{array_index, is_after_last, is_array_index};

const GREATEST: u64 = 9_007_199_254_740_991;

/// Each token, whether it is an array index, and its value where it has one.
#[test]
fn tokens_are_judged_as_section_4_says() {
    let thousand = "9".repeat(1000);
    let table: &[(&str, bool, Option<u64>)] = &[
        ("0", true, Some(0)),
        ("1", true, Some(1)),
        ("9", true, Some(9)),
        ("10", true, Some(10)),
        ("123456789", true, Some(123_456_789)),
        ("9007199254740990", true, Some(GREATEST - 1)),
        ("9007199254740991", true, Some(GREATEST)),
        // Past 2^53 - 1 it is an array index and has no value.
        ("9007199254740992", true, None),
        ("9999999999999999", true, None),
        ("10000000000000000", true, None),
        ("18446744073709551615", true, None),
        ("18446744073709551616", true, None),
        (&thousand, true, None),
        // What is no array index.
        ("", false, None),
        ("00", false, None),
        ("01", false, None),
        ("007", false, None),
        ("-", false, None),
        ("-1", false, None),
        ("+1", false, None),
        ("1.0", false, None),
        ("1e3", false, None),
        ("0x1", false, None),
        (" 1", false, None),
        ("1 ", false, None),
        ("1\n", false, None),
        ("0\n", false, None),
        ("\n1", false, None),
        ("1_000", false, None),
        ("a", false, None),
        ("~0", false, None),
        // Digits of other scripts, which a host's own reader takes.
        ("\u{663}", false, None),
        ("\u{ff11}", false, None),
        ("1\u{663}", false, None),
        ("\u{e9}", false, None),
    ];
    for &(token, index, value) in table {
        let shown: String = token.chars().take(20).collect();
        assert_eq!(is_array_index(token), index, "{shown:?}");
        assert_eq!(array_index(token), value, "{shown:?}");
    }
}

#[test]
fn only_a_hyphen_is_the_element_after_the_last() {
    assert!(is_after_last("-"));
    for token in [
        "", "--", " -", "- ", "-\n", "\u{2010}", "\u{2212}", "0", "~", "a", "-0",
    ] {
        assert!(!is_after_last(token), "{token:?}");
    }
    assert!(!is_array_index("-") && array_index("-").is_none());
}

/// Every ASCII character alone is no array index but the digits, and 0 to 9 are.
#[test]
fn every_ascii_character_alone() {
    for byte in 0..=127u8 {
        let token = char::from(byte).to_string();
        let digit = byte.is_ascii_digit();
        assert_eq!(is_array_index(&token), digit, "{byte}");
        assert_eq!(array_index(&token), digit.then(|| u64::from(byte - b'0')));
        assert_eq!(is_after_last(&token), byte == b'-');
    }
}
