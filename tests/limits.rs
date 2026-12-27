//! The limits at their sizes: 1,024 code points for a pointer and 8,192 for a fragment, each
//! and one more, by default and at the upper bounds of 8,192 and 65,536. The suite holds these
//! texts too, and a text of any size here.

use ltr8_jsonpointer::{Constraint, Form, JsonPointer, JsonPointerFormat, JsonPointerParserError};

fn constraint(error: &JsonPointerParserError) -> Constraint {
    match error {
        JsonPointerParserError::Length { constraint, .. } => *constraint,
        other => panic!("{other:?} is no refusal of an option"),
    }
}

fn read<T: AsRef<[u8]> + ?Sized>(
    fragment: bool,
    text: &T,
) -> Result<JsonPointer, JsonPointerParserError> {
    if fragment {
        JsonPointerFormat::FRAGMENT.read(text)
    } else {
        JsonPointerFormat::STANDARD.read(text)
    }
}

/// Every read of the kind that has the default limit, answered for a text.
fn plain(fragment: bool, text: &[u8]) -> Vec<Result<JsonPointer, JsonPointerParserError>> {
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
        JsonPointerFormat::FRAGMENT.is_valid(text)
    } else {
        JsonPointerFormat::STANDARD.is_valid(text)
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

/// The default limit is in code points, so a character of any width counts one, and each maximal
/// subpart of octets that are no UTF-8 counts one. Each width is read at the limit and one under,
/// and refused one over.
#[test]
fn a_pointer_of_1024_code_points_is_read_and_one_more_is_refused() {
    let a = |n| format!("/{}", "a".repeat(n));
    assert_eq!(a(1023).len(), 1024);
    at_the_default(false, &a(1023), &a(1024));
    for (name, character, octets) in [
        ("one octet", "a", 1),
        ("two octets", "\u{e9}", 2),
        ("three octets", "\u{20ac}", 3),
        ("four octets", "\u{1F600}", 4),
    ] {
        assert_eq!(character.len(), octets, "{name}");
        let text = |n| format!("/{}", character.repeat(n));
        at_the_default(false, &text(1023), &text(1024));
        // One under the limit is read too.
        assert!(
            JsonPointerFormat::STANDARD.read(&text(1022)).is_ok(),
            "{name}"
        );
    }
    // The octets of a pointer of 1,024 characters of four are 4,093: more than the limit, and read.
    assert_eq!(format!("/{}", "\u{1F600}".repeat(1023)).len(), 4093);
    // An escape is two code points, and the text is counted as it is written.
    let escapes = format!("/{}", "~0".repeat(511));
    assert_eq!(escapes.chars().count(), 1023);
    at_the_default(false, &format!("{escapes}a"), &format!("{escapes}ab"));
    // Characters of four octets, then plain ones, to 1,024 code points.
    let faces = format!("/{}", "\u{1F600}".repeat(1020));
    at_the_default(false, &format!("{faces}abc"), &format!("{faces}abcd"));
}

/// Octets that are no UTF-8 are counted as the text that a decoder writing one U+FFFD for each
/// maximal subpart makes. Such a text is refused for its length when it is long, and for its
/// encoding when it is not.
#[test]
fn each_maximal_subpart_of_octets_that_are_no_utf8_counts_one_code_point() {
    for (name, subpart) in [
        ("a sequence of two cut short", &[0xE2u8, 0x82][..]),
        ("a sequence of three cut short", &[0xF0, 0x9F, 0x98]),
        ("a continuation octet alone", &[0x80]),
        ("an octet that begins nothing", &[0xFF]),
        (
            "a lead that its follower is out of range for",
            &[0xE0, 0x80],
        ),
    ] {
        // `E0 80` is two subparts, `E0` and `80`, and the others are one.
        let each = if name.starts_with("a lead") { 2 } else { 1 };
        let make = |count: usize| {
            let mut octets = vec![b'/'];
            octets.extend(subpart.repeat(count));
            octets
        };
        let at_most = 1023 / each;
        let refused = JsonPointerFormat::STANDARD
            .read(&make(at_most))
            .unwrap_err();
        assert!(
            matches!(refused, JsonPointerParserError::Syntax { .. }),
            "{name}: {refused:?}"
        );
        let over = JsonPointerFormat::STANDARD
            .read(&make(1024 / each + 1))
            .unwrap_err();
        assert_eq!(constraint(&over), Constraint::MaxLength, "{name}");
    }
    // `ED A0 80` is three subparts: the slash and three are four.
    let format = JsonPointerFormat::builder().max_length(3).build().unwrap();
    assert_eq!(
        constraint(&format.read(&[b'/', 0xED, 0xA0, 0x80]).unwrap_err()),
        Constraint::MaxLength
    );
    let format = JsonPointerFormat::builder().max_length(4).build().unwrap();
    assert!(matches!(
        format.read(&[b'/', 0xED, 0xA0, 0x80]).unwrap_err(),
        JsonPointerParserError::Syntax { .. }
    ));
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
        JsonPointerFormat::STANDARD.read(&pointer_text).is_err()
            && JsonPointerFormat::FRAGMENT.read(&pointer_text).is_ok()
    );
}

/// A format at its upper bound reads the text of that length, and refuses one more.
#[test]
fn the_upper_bounds_are_read_and_one_more_is_refused() {
    for (fragment, bound) in [(false, 8192), (true, 65536)] {
        let format = if fragment {
            JsonPointerFormat::builder().form(Form::Fragment)
        } else {
            JsonPointerFormat::builder()
        }
        .max_length(bound as u64)
        .build()
        .unwrap();
        let text = format!("/{}", "a".repeat(bound - 1));
        assert!(format.read(&text).is_ok() && format.is_valid(&text));
        let more = format!("{text}a");
        assert_eq!(
            constraint(&format.read(&more).unwrap_err()),
            Constraint::MaxLength
        );
        assert!(!format.is_valid(&more));
        // The default, by comparison, refuses the first.
        assert!(!valid(fragment, text.as_bytes()));
    }
}

/// A `min_length` admits a text of that length and refuses one of fewer code points, in each.
#[test]
fn a_text_shorter_than_min_length_is_refused_and_one_as_long_is_read() {
    for fragment in [false, true] {
        let build = |min| {
            if fragment {
                JsonPointerFormat::builder().form(Form::Fragment)
            } else {
                JsonPointerFormat::builder()
            }
            .min_length(min)
            .build()
            .unwrap()
        };
        let format = build(5);
        assert!(format.read("/abcd").is_ok() && format.is_valid("/abcd"));
        assert!(format.read("/abcde").is_ok());
        for short in ["/abc", "/", ""] {
            assert_eq!(
                constraint(&format.read(short).unwrap_err()),
                Constraint::MinLength
            );
            assert!(!format.is_valid(short));
        }
        // A character counts one: the slash and four of any width are five, and of the fragment
        // `%C3%A9` is six.
        let (short, enough) = if fragment {
            ("/%C3", "/%C3%A9")
        } else {
            ("/\u{1F600}\u{e9}\u{20ac}", "/\u{1F600}\u{e9}\u{20ac}a")
        };
        assert_eq!(
            constraint(&format.read(short).unwrap_err()),
            Constraint::MinLength
        );
        assert!(format.read(enough).is_ok());
        // The empty text is refused by a least length of 1, and read by a least of 0.
        assert_eq!(
            constraint(&build(1).read("").unwrap_err()),
            Constraint::MinLength
        );
        assert!(build(0).read("").is_ok());
    }
}

/// A length is judged before the text's form is, so a text of the wrong length is refused for it
/// whatever else is wrong, and `min_length` is judged before `max_length`.
#[test]
fn the_length_is_refused_whatever_else_is_wrong() {
    let long_and_wrong = [0xFFu8; 1025]; // 1,025 subparts.
    assert_eq!(
        constraint(
            &JsonPointerFormat::STANDARD
                .read(&long_and_wrong)
                .unwrap_err()
        ),
        Constraint::MaxLength
    );
    let long_fragment = [b' '; 8193];
    assert_eq!(
        constraint(
            &JsonPointerFormat::FRAGMENT
                .read(&long_fragment)
                .unwrap_err()
        ),
        Constraint::MaxLength
    );
    let format = JsonPointerFormat::builder().min_length(5).build().unwrap();
    for short_and_wrong in ["a", "~", "\u{e9}", "/~"] {
        assert_eq!(
            constraint(&format.read(short_and_wrong).unwrap_err()),
            Constraint::MinLength
        );
    }
    let format = JsonPointerFormat::builder()
        .form(Form::Fragment)
        .max_length(3)
        .build()
        .unwrap();
    assert_eq!(
        constraint(&format.read("/a b").unwrap_err()),
        Constraint::MaxLength
    );
    assert!(matches!(
        format.read("%").unwrap_err(),
        JsonPointerParserError::Syntax { .. }
    ));
}

/// A `max_length` of 0 admits the empty text and nothing more.
#[test]
fn a_max_length_of_0_admits_the_empty_text_alone() {
    for fragment in [false, true] {
        let format = if fragment {
            JsonPointerFormat::builder().form(Form::Fragment)
        } else {
            JsonPointerFormat::builder()
        }
        .max_length(0)
        .build()
        .unwrap();
        assert_eq!(format.read("").unwrap(), JsonPointer::default());
        for more in ["/", "a", "~"] {
            assert_eq!(
                constraint(&format.read(more).unwrap_err()),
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
    assert!(JsonPointerFormat::STANDARD.read(&larger[100..1124]).is_ok());
    assert!(
        JsonPointerFormat::STANDARD
            .read(&larger[100..1125])
            .is_err()
    );
    assert_eq!(
        constraint(
            &JsonPointerFormat::STANDARD
                .read(&larger[100..1125])
                .unwrap_err()
        ),
        Constraint::MaxLength
    );
    assert!(JsonPointerFormat::STANDARD.read(&larger[100..101]).is_ok());
}

/// A text of any size past a limit is refused from its length. One GiB of zero bytes, which are no
/// pointer and no fragment, are refused for their size, and not for their first byte, which is no
/// `/`. The check and the quiet read never touch the memory, since it is zero; `read` counts the
/// code points for its error, and reads every byte to do it.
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
        let format = if fragment {
            JsonPointerFormat::builder().form(Form::Fragment)
        } else {
            JsonPointerFormat::builder()
        }
        .max_length(bound)
        .build()
        .unwrap();
        assert_eq!(
            constraint(&format.read(&text).unwrap_err()),
            Constraint::MaxLength
        );
        assert!(!format.is_valid(&text));
        assert!(format.try_read(&text).is_none());
        let JsonPointerParserError::Length { count, .. } = format.read(&text).unwrap_err() else {
            panic!("no length");
        };
        assert_eq!(count, 1 << 30);
    }
}
