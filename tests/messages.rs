//! The messages and the `Debug` of the refusals, whole. A message is each port's own and is for
//! reading, but it holds nothing of the text, and a test that compared less would let a refused
//! byte into it.

use ltr8_jsonpointer::{Form, JsonPointerFormat, JsonPointerParserError};

/// Each refusal of the syntax, by the text refused: its message, and its `Debug`. The text starts
/// with a character beyond ASCII where the grammar admits one, so that no index is 0 by chance and
/// each counts bytes.
#[test]
fn a_refusal_of_the_syntax_says_what_and_where_and_nothing_of_the_text() {
    let pointer = |text: &[u8]| JsonPointerFormat::STANDARD.read(text).unwrap_err();
    let fragment = |text: &[u8]| JsonPointerFormat::FRAGMENT.read(text).unwrap_err();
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
        let refusal = JsonPointerFormat::STANDARD.read(text).unwrap_err();
        assert!(!refusal.to_string().contains("SECRET"));
        assert!(!format!("{refusal:?}").contains("SECRET"));
    }
    let format = JsonPointerFormat::builder().max_length(3).build().unwrap();
    let refusal = format.read("/SECRET").unwrap_err();
    assert!(!refusal.to_string().contains("SECRET"));
    assert!(!format!("{refusal:?}").contains("SECRET"));
}

/// A refusal of a length carries the figure the length was held to, the default where `max_length`
/// is not set.
#[test]
fn a_refusal_of_a_length_carries_its_bound() {
    let figure = |error: JsonPointerParserError| match error {
        JsonPointerParserError::Length { bound, .. } => bound,
        other => panic!("{other:?} is no constraint"),
    };
    let default = JsonPointerFormat::builder().build().unwrap();
    assert_eq!(
        figure(default.read(&format!("/{}", "a".repeat(1100))).unwrap_err()),
        1024
    );
    let fragment = JsonPointerFormat::builder()
        .form(Form::Fragment)
        .build()
        .unwrap();
    assert_eq!(figure(fragment.read(&"a".repeat(9000)).unwrap_err()), 8192);
}

/// A refusal of a length says which bound, the count and the bound, and holds no text.
#[test]
fn a_refusal_of_an_option_names_the_option() {
    let longer = JsonPointerFormat::builder().max_length(3).build().unwrap();
    let shorter = JsonPointerFormat::builder().min_length(5).build().unwrap();
    let refusal = longer.read("/\u{e9}\u{e9}\u{e9}").unwrap_err();
    assert_eq!(
        refusal.to_string(),
        "the text is 4 code points, longer than max_length, 3"
    );
    assert_eq!(
        format!("{refusal:?}"),
        "Length { constraint: MaxLength, count: 4, bound: 3 }"
    );
    let refusal = shorter.read("/\u{e9}").unwrap_err();
    assert_eq!(
        refusal.to_string(),
        "the text is 2 code points, shorter than min_length, 5"
    );
    assert_eq!(
        format!("{refusal:?}"),
        "Length { constraint: MinLength, count: 2, bound: 5 }"
    );
    // One is in the singular.
    assert_eq!(
        shorter.read("/").unwrap_err().to_string(),
        "the text is 1 code point, shorter than min_length, 5"
    );
}

/// Options that make no format say why, whole, and a format shows its options.
#[test]
fn a_build_refusal_says_why_and_a_format_shows_its_options() {
    let build = |fragment: bool, min: u64, max: u64| {
        let builder = if fragment {
            JsonPointerFormat::builder().form(Form::Fragment)
        } else {
            JsonPointerFormat::builder()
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
    let format = JsonPointerFormat::builder().min_length(2).build().unwrap();
    assert_eq!(
        format!("{format:?}"),
        "JsonPointerFormat { form: Text, min_length: 2, max_length: 1024 }"
    );
    assert_eq!(
        format!(
            "{:?}",
            JsonPointerFormat::builder()
                .form(Form::Fragment)
                .max_length(7)
        ),
        "JsonPointerFormatBuilder { form: Fragment, min_length: None, max_length: Some(7) }"
    );
}

/// Every refusing path, with a text that holds a recognisable piece: no message, no `Debug` and no
/// `source` holds any of it, and none names a character of it by its code point.
#[test]
fn every_refusing_path_holds_nothing_of_the_text() {
    use core::error::Error;
    let pieces = ["SECRET", "s\u{e9}cr\u{20ac}t\u{1F600}"];
    let mut refusals = Vec::new();
    for piece in pieces {
        let bad: [Vec<u8>; 6] = [
            format!("/{piece}~").into_bytes(),
            format!("{piece}/").into_bytes(),
            [format!("/{piece}").as_bytes(), &[0xE2, 0x82]].concat(),
            [format!("/{piece}").as_bytes(), &[0xFF]].concat(),
            format!("/{piece}~~").into_bytes(),
            format!("/{piece}").repeat(2000).into_bytes(),
        ];
        for text in &bad {
            refusals.push(JsonPointerFormat::STANDARD.read(text).unwrap_err());
        }
        let fragments: [Vec<u8>; 7] = [
            format!("/{piece}#").into_bytes(),
            format!("/{piece}%").into_bytes(),
            b"/SECRET%C3%28".to_vec(),
            b"/SECRET%E2%82".to_vec(),
            b"/SECRET%FF".to_vec(),
            b"/SECRET%7E".to_vec(),
            format!("/{}", "SECRET".repeat(2000)).into_bytes(),
        ];
        for text in &fragments {
            refusals.push(JsonPointerFormat::FRAGMENT.read(text).unwrap_err());
        }
        let options = JsonPointerFormat::builder()
            .min_length(100)
            .max_length(100)
            .build()
            .unwrap();
        refusals.push(options.read(piece).unwrap_err());
        refusals.push(options.read(piece.repeat(100).as_str()).unwrap_err());
    }
    assert_eq!(refusals.len(), 30);
    for refusal in refusals {
        let shown = [
            refusal.to_string(),
            format!("{refusal:?}"),
            format!("{refusal:#?}"),
        ];
        for shown in shown {
            for part in ["SECRET", "s\u{e9}cr", "\u{20ac}", "\u{1F600}", "U+"] {
                assert!(!shown.contains(part), "{shown:?} holds {part:?}");
            }
        }
        assert!(refusal.source().is_none());
    }
}

/// No refusal's words, its message or its `Debug`, hold three characters of `~`, `/` or `%` in a
/// row taken from the input: of texts made of those three and others, read as a pointer and as a
/// fragment under bounds that refuse some for their length, and written as given. The words are
/// the library's own and say nothing of the text.
#[test]
fn no_refusal_holds_three_characters_of_the_input_s_punctuation() {
    let pieces = [
        "~", "/", "%", "~~", "//", "%%", "~/%", "a", "%2F", "%7E", "\u{e9}", " ", "#",
    ];
    let formats = [
        JsonPointerFormat::STANDARD,
        JsonPointerFormat::FRAGMENT,
        JsonPointerFormat::builder().max_length(4).build().unwrap(),
        JsonPointerFormat::builder()
            .form(Form::Fragment)
            .min_length(9)
            .build()
            .unwrap(),
    ];
    let mut seed: u64 = 0x0050_554E_4354;
    let mut next = |end: usize| {
        seed = seed
            .wrapping_mul(6_364_136_223_846_793_005)
            .wrapping_add(1_442_695_040_888_963_407);
        (seed >> 33) as usize % end
    };
    let mut refused = 0;
    for _ in 0..20_000 {
        let text: String = (0..1 + next(8))
            .map(|_| pieces[next(pieces.len())])
            .collect();
        let runs: Vec<&str> = (0..text.len().saturating_sub(2))
            .filter_map(|at| text.get(at..at + 3))
            .filter(|run| run.chars().all(|c| matches!(c, '~' | '/' | '%')))
            .collect();
        for format in formats {
            let errors = [
                format.read(&text).err(),
                format.write_str(&mut String::new(), &text).err(),
            ];
            for error in errors.into_iter().flatten() {
                refused += 1;
                let words = format!("{error} {error:?}");
                for run in &runs {
                    assert!(!words.contains(run), "{words:?} holds {run:?} of {text:?}");
                }
            }
        }
    }
    assert!(refused > 50_000, "{refused}");
}
