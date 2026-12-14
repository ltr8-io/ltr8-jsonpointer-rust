//! The messages and the `Debug` of the refusals, whole. A message is each port's own and is for
//! reading, but it holds nothing of the text, and a test that compared less would let a refused
//! byte into it.

use ltr8_jsonpointer::{JsonPointer, JsonPointerParser};

/// Each refusal of the syntax, by the text refused: its message, and its `Debug`. The text starts
/// with a character beyond ASCII where the grammar admits one, so that no index is 0 by chance and
/// each counts bytes.
#[test]
fn a_refusal_of_the_syntax_says_what_and_where_and_nothing_of_the_text() {
    let pointer = |text: &[u8]| JsonPointer::parse(text).unwrap_err();
    let fragment = |text: &[u8]| JsonPointer::parse_fragment(text).unwrap_err();
    let cases: [(_, &str, &str); 7] = [
        (
            pointer("\u{e9}/a".as_bytes()),
            "a pointer that is not empty does not start with a slash, at byte 0",
            "Syntax { reason: Start, index: 0 }",
        ),
        (
            pointer("/\u{e9}\u{20ac}~2".as_bytes()),
            "a tilde that is not followed by 0 or 1, at byte 6",
            "Syntax { reason: Escape, index: 6 }",
        ),
        (
            pointer(b"/\xC3\xA9\xE2\x82"),
            "octets that are not UTF-8, from byte 3",
            "Syntax { reason: Encoding, index: 3 }",
        ),
        (
            fragment(b"/a b"),
            "a character that a fragment does not hold, at byte 2",
            "Syntax { reason: Character, index: 2 }",
        ),
        (
            fragment("/\u{e9}".as_bytes()),
            "a character that a fragment does not hold, at byte 1",
            "Syntax { reason: Character, index: 1 }",
        ),
        (
            fragment(b"/ab%4"),
            "a percent sign without two hexadecimal digits, at byte 3",
            "Syntax { reason: Percent, index: 3 }",
        ),
        (
            fragment(b"/%C3%A9/%7E2"),
            "a tilde that is not followed by 0 or 1, at byte 8",
            "Syntax { reason: Escape, index: 8 }",
        ),
    ];
    for (refusal, message, debug) in cases {
        assert_eq!(refusal.to_string(), message);
        assert_eq!(format!("{refusal:?}"), debug);
    }
}

/// The text refused never reaches a message or a `Debug`.
#[test]
fn a_refusal_holds_nothing_of_the_text() {
    for text in ["SECRET", "/SECRET~", "/\u{e9}SECRET~9"] {
        let refusal = JsonPointer::parse(text).unwrap_err();
        assert!(!refusal.to_string().contains("SECRET"));
        assert!(!format!("{refusal:?}").contains("SECRET"));
    }
    let parser = JsonPointerParser::builder().max_length(3).build().unwrap();
    let refusal = parser.parse("/SECRET").unwrap_err();
    assert!(!refusal.to_string().contains("SECRET"));
    assert!(!format!("{refusal:?}").contains("SECRET"));
}

/// A refusal of an option says which, and holds no text and no number.
#[test]
fn a_refusal_of_an_option_names_the_option() {
    let longer = JsonPointerParser::builder().max_length(3).build().unwrap();
    let shorter = JsonPointerParser::builder().min_length(5).build().unwrap();
    let refusal = longer.parse("/\u{e9}\u{e9}").unwrap_err();
    assert_eq!(refusal.to_string(), "the text is longer than max_length");
    assert_eq!(
        format!("{refusal:?}"),
        "Constraint { constraint: MaxLength }"
    );
    let refusal = shorter.parse("/\u{e9}").unwrap_err();
    assert_eq!(refusal.to_string(), "the text is shorter than min_length");
    assert_eq!(
        format!("{refusal:?}"),
        "Constraint { constraint: MinLength }"
    );
}

/// Options that make no parser say why, whole, and a parser shows its options.
#[test]
fn a_build_refusal_says_why_and_a_parser_shows_its_options() {
    let build = |fragment: bool, min: usize, max: usize| {
        let builder = if fragment {
            JsonPointerParser::fragment_builder()
        } else {
            JsonPointerParser::builder()
        };
        builder.min_length(min).max_length(max).build().unwrap_err()
    };
    let cases = [
        (
            build(false, 0, 8193),
            "max_length is above 8192, the most for a pointer",
        ),
        (
            build(true, 0, 65537),
            "max_length is above 65536, the most for a fragment",
        ),
        (build(false, 3, 2), "min_length is above max_length"),
        (build(true, 3, 2), "min_length is above max_length"),
        (
            build(false, 9000, 8193),
            "max_length is above 8192, the most for a pointer",
        ),
    ];
    for (refusal, message) in cases {
        assert_eq!(refusal.to_string(), message);
        assert_eq!(format!("{refusal:?}"), format!("BuildError({message:?})"));
    }
    let parser = JsonPointerParser::builder().min_length(2).build().unwrap();
    assert_eq!(
        format!("{parser:?}"),
        "JsonPointerParser { kind: Pointer, min_length: Some(2), max_length: None }"
    );
    assert_eq!(
        format!("{:?}", JsonPointerParser::fragment_builder().max_length(7)),
        "JsonPointerParserBuilder { parser: JsonPointerParser { kind: Fragment, min_length: None, \
         max_length: Some(7) } }"
    );
}
