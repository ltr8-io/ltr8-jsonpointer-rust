//! The limits at their sizes: 1,024 octets of UTF-8 for a pointer and 8,192 for a fragment, each
//! and one more, by default and at the upper bounds of 8,192 and 65,536. The suite holds these
//! texts too, and a text of any size here.

use ltr8_jsonpointer::{Constraint, JsonPointer, JsonPointerError, JsonPointerParser};

fn constraint(error: &JsonPointerError) -> Constraint {
    match error {
        JsonPointerError::Constraint { constraint, .. } => *constraint,
        other => panic!("{other:?} is no refusal of an option"),
    }
}

fn read<T: AsRef<[u8]> + ?Sized>(
    fragment: bool,
    text: &T,
) -> Result<JsonPointer, JsonPointerError> {
    if fragment {
        JsonPointer::parse_fragment(text)
    } else {
        JsonPointer::parse(text)
    }
}

/// Every read of the kind that has the default limit, answered for a text.
fn plain(fragment: bool, text: &[u8]) -> Vec<Result<JsonPointer, JsonPointerError>> {
    let mut larger = b"~/#".to_vec();
    larger.extend(text);
    larger.extend(b"%~");
    let mut answers = vec![
        read(fragment, text),
        read(fragment, &larger[3..3 + text.len()]),
    ];
    if let Ok(text) = std::str::from_utf8(text) {
        answers.push(read(fragment, text));
        answers.push(read(fragment, &text.to_owned()));
        if !fragment {
            answers.push(text.parse());
        }
    }
    answers
}

fn valid(fragment: bool, text: &[u8]) -> bool {
    if fragment {
        JsonPointer::is_valid_fragment(text)
    } else {
        JsonPointer::is_valid(text)
    }
}

/// A text that is read, and one more octet that is refused for `max_length`, through every read.
fn at_the_default(fragment: bool, text: &str, one_more: &str) {
    for answer in plain(fragment, text.as_bytes()) {
        assert!(answer.is_ok(), "{answer:?}");
    }
    assert!(valid(fragment, text.as_bytes()));
    for answer in plain(fragment, one_more.as_bytes()) {
        assert_eq!(constraint(&answer.unwrap_err()), Constraint::MaxLength);
    }
    assert!(!valid(fragment, one_more.as_bytes()));
}

#[test]
fn a_pointer_of_1024_octets_is_read_and_one_more_is_refused() {
    let a = |n| format!("/{}", "a".repeat(n));
    assert_eq!(a(1023).len(), 1024);
    at_the_default(false, &a(1023), &a(1024));
    // A character is its octets: 341 of three after the slash are 1,024.
    let euro = |n| format!("/{}", "\u{20ac}".repeat(n));
    at_the_default(false, &euro(341), &euro(342));
    // Two of two, and one of one, make 1,024: the lengths of the text as it is written.
    let accents = format!("/{}a", "\u{e9}".repeat(511));
    assert_eq!(accents.len(), 1024);
    at_the_default(false, &accents, &format!("{accents}a"));
    let escapes = format!("/{}", "~0".repeat(511));
    assert_eq!(escapes.len(), 1023);
    at_the_default(false, &format!("{escapes}a"), &format!("{escapes}ab"));
    // Four octets a character, and a character beyond the Basic Multilingual Plane.
    let faces = format!("/{}", "\u{1F600}".repeat(255));
    assert_eq!(faces.len(), 1021);
    at_the_default(false, &format!("{faces}abc"), &format!("{faces}abcd"));
}

#[test]
fn a_fragment_of_8192_octets_is_read_and_one_more_is_refused() {
    let a = |n| format!("/{}", "a".repeat(n));
    at_the_default(true, &a(8191), &a(8192));
    // A percent-encoded octet counts three, and a character of two octets six.
    let encoded = format!("/{}", "%C3%A9".repeat(1365));
    assert_eq!(encoded.len(), 8191);
    at_the_default(true, &format!("{encoded}a"), &format!("{encoded}ab"));
    let pointer_text = a(1024);
    // A pointer of more than its limit is a fragment of fewer than its own.
    assert!(
        JsonPointer::parse(&pointer_text).is_err()
            && JsonPointer::parse_fragment(&pointer_text).is_ok()
    );
}

/// A parser at its upper bound reads the text of that length, and refuses one more.
#[test]
fn the_upper_bounds_are_read_and_one_more_is_refused() {
    for (fragment, bound) in [(false, 8192), (true, 65536)] {
        let parser = if fragment {
            JsonPointerParser::fragment_builder()
        } else {
            JsonPointerParser::builder()
        }
        .max_length(bound)
        .build()
        .unwrap();
        let text = format!("/{}", "a".repeat(bound - 1));
        assert!(parser.parse(&text).is_ok() && parser.is_valid(&text));
        let more = format!("{text}a");
        assert_eq!(
            constraint(&parser.parse(&more).unwrap_err()),
            Constraint::MaxLength
        );
        assert!(!parser.is_valid(&more));
        // The default, by comparison, refuses the first.
        assert!(!valid(fragment, text.as_bytes()));
    }
}

/// A `min_length` admits a text of that length and refuses one of fewer octets, in each.
#[test]
fn a_text_shorter_than_min_length_is_refused_and_one_as_long_is_read() {
    for fragment in [false, true] {
        let build = |min| {
            if fragment {
                JsonPointerParser::fragment_builder()
            } else {
                JsonPointerParser::builder()
            }
            .min_length(min)
            .build()
            .unwrap()
        };
        let parser = build(5);
        assert!(parser.parse("/abcd").is_ok() && parser.is_valid("/abcd"));
        assert!(parser.parse("/abcde").is_ok());
        for short in ["/abc", "/", ""] {
            assert_eq!(
                constraint(&parser.parse(short).unwrap_err()),
                Constraint::MinLength
            );
            assert!(!parser.is_valid(short));
        }
        // A character counts its octets, the slash and an `a` and a character of two are four, and
        // of the fragment the same written as `%C3%A9`, which are six.
        let (short, enough) = if fragment {
            ("/%C3", "/%C3%A9")
        } else {
            ("/\u{e9}a", "/\u{e9}\u{e9}")
        };
        assert_eq!(
            constraint(&parser.parse(short).unwrap_err()),
            Constraint::MinLength
        );
        assert!(parser.parse(enough).is_ok());
        // The empty text is refused by a least length of 1, and read by a least of 0.
        assert_eq!(
            constraint(&build(1).parse("").unwrap_err()),
            Constraint::MinLength
        );
        assert!(build(0).parse("").is_ok());
    }
}

/// A length is judged before any byte is read, so a text of the wrong length is refused for it
/// whatever else is wrong, and `min_length` is judged before `max_length`.
#[test]
fn the_length_is_refused_whatever_else_is_wrong() {
    let long_and_wrong = [0xFFu8; 1025];
    assert_eq!(
        constraint(&JsonPointer::parse(&long_and_wrong).unwrap_err()),
        Constraint::MaxLength
    );
    let long_fragment = [b' '; 8193];
    assert_eq!(
        constraint(&JsonPointer::parse_fragment(&long_fragment).unwrap_err()),
        Constraint::MaxLength
    );
    let parser = JsonPointerParser::builder().min_length(5).build().unwrap();
    for short_and_wrong in ["a", "~", "\u{e9}", "/~"] {
        assert_eq!(
            constraint(&parser.parse(short_and_wrong).unwrap_err()),
            Constraint::MinLength
        );
    }
    let parser = JsonPointerParser::fragment_builder()
        .max_length(3)
        .build()
        .unwrap();
    assert_eq!(
        constraint(&parser.parse("/a b").unwrap_err()),
        Constraint::MaxLength
    );
    assert!(matches!(
        parser.parse("%").unwrap_err(),
        JsonPointerError::Syntax { .. }
    ));
}

/// A `max_length` of 0 admits the empty text and nothing more.
#[test]
fn a_max_length_of_0_admits_the_empty_text_alone() {
    for fragment in [false, true] {
        let parser = if fragment {
            JsonPointerParser::fragment_builder()
        } else {
            JsonPointerParser::builder()
        }
        .max_length(0)
        .build()
        .unwrap();
        assert_eq!(parser.parse("").unwrap(), JsonPointer::default());
        for more in ["/", "a", "~"] {
            assert_eq!(
                constraint(&parser.parse(more).unwrap_err()),
                Constraint::MaxLength
            );
        }
    }
}

/// A range of a larger text is held to the range's length: what stands round it is not counted.
#[test]
fn a_range_is_held_to_its_own_length() {
    let mut larger = vec![b'~'; 100];
    larger.extend(b"/");
    larger.extend(vec![b'a'; 1023]);
    larger.extend(vec![b'~'; 5000]);
    assert!(JsonPointer::parse(&larger[100..1124]).is_ok());
    assert!(JsonPointer::parse(&larger[100..1125]).is_err());
    assert_eq!(
        constraint(&JsonPointer::parse(&larger[100..1125]).unwrap_err()),
        Constraint::MaxLength
    );
    assert!(JsonPointer::parse(&larger[100..101]).is_ok());
}

/// A text of any size past a limit is refused from its length, and its bytes are not read. One GiB
/// of zero bytes, which are no pointer and no fragment, are refused for their size, and not for
/// their first byte, which is no `/`. The memory is never touched, since it is zero.
#[cfg(target_pointer_width = "64")]
#[test]
fn a_text_of_any_size_is_refused_for_its_size_alone() {
    let size = 1usize << 30;
    let text = vec![0u8; size];
    for fragment in [false, true] {
        // Each read is given the text itself, and no copy of it: a copy would touch every page.
        assert_eq!(
            constraint(&read(fragment, &text).unwrap_err()),
            Constraint::MaxLength
        );
        assert_eq!(
            constraint(&read(fragment, text.as_slice()).unwrap_err()),
            Constraint::MaxLength
        );
        assert!(!valid(fragment, &text));
        let bound = if fragment { 65536 } else { 8192 };
        let parser = if fragment {
            JsonPointerParser::fragment_builder()
        } else {
            JsonPointerParser::builder()
        }
        .max_length(bound)
        .build()
        .unwrap();
        assert_eq!(
            constraint(&parser.parse(&text).unwrap_err()),
            Constraint::MaxLength
        );
        assert!(!parser.is_valid(&text));
    }
}
