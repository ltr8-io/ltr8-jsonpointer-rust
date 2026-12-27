//! Octets that are no UTF-8, asked of every entry point that takes octets: each kind of fault of
//! Table 3-7 of the Unicode Standard, with the fault as the last octet, alone in its array and as a
//! range of a larger one, as a pointer, as a fragment that encodes them and as a fragment that
//! holds them raw.

use ltr8_jsonpointer::{Form, JsonPointer, JsonPointerFormat, JsonPointerParserError, Reason};

/// A sequence of octets and the place of the first that is not well-formed, which is where its
/// first sequence that is not begins. `None` is well-formed.
const KINDS: &[(&[u8], Option<usize>)] = &[
    // An octet that begins no sequence.
    (b"\x80", Some(0)),
    (b"\xBF", Some(0)),
    (b"\xC0", Some(0)),
    (b"\xC1\xBF", Some(0)),
    (b"\xF5\x80\x80\x80", Some(0)),
    (b"\xF8", Some(0)),
    (b"\xFE", Some(0)),
    (b"\xFF", Some(0)),
    // A sequence cut short, by the end and by another octet.
    (b"\xC2", Some(0)),
    (b"\xC2A", Some(0)),
    (b"\xE2\x82", Some(0)),
    (b"\xE2\x82A", Some(0)),
    (b"\xE2", Some(0)),
    (b"\xF0\x9F\x98", Some(0)),
    (b"\xF0\x9F\x98A", Some(0)),
    (b"\xF0\x9F", Some(0)),
    (b"\xF0", Some(0)),
    (b"\xC3\xC3\xA9", Some(0)),
    // Overlong forms.
    (b"\xC0\x80", Some(0)),
    (b"\xE0\x80\x80", Some(0)),
    (b"\xE0\x9F\xBF", Some(0)),
    (b"\xF0\x80\x80\x80", Some(0)),
    (b"\xF0\x8F\xBF\xBF", Some(0)),
    // Encoded surrogates, and what is past U+10FFFF.
    (b"\xED\xA0\x80", Some(0)),
    (b"\xED\xBF\xBF", Some(0)),
    (b"\xF4\x90\x80\x80", Some(0)),
    (b"\xF4\xBF\xBF\xBF", Some(0)),
    // A fault after a sequence that is well-formed.
    (b"A\x80", Some(1)),
    (b"\xC3\xA9\xE2\x82", Some(2)),
    (b"\xC3\xA9\xC3\xA9\xFF", Some(4)),
    (b"\xE2\x82\xAC\xF0\x9F\x98", Some(3)),
    (b"A\xED\xA0\x80", Some(1)),
    (b"AB\xF4\x90\x80\x80", Some(2)),
    // The limits of each range, which are well-formed.
    (b"\xC2\x80", None),
    (b"\xDF\xBF", None),
    (b"\xE0\xA0\x80", None),
    (b"\xED\x9F\xBF", None),
    (b"\xEE\x80\x80", None),
    (b"\xEF\xBF\xBF", None),
    (b"\xF0\x90\x80\x80", None),
    (b"\xF4\x8F\xBF\xBF", None),
    (b"A\xC3\xA9", None),
];

/// What stands before the octets, as the start of a text, where a pointer has one.
const BEFORE: &[&[u8]] = &[b"/", b"/a/", b"/~0/~1", b"/\xC3\xA9/", b""];

fn percent(octets: &[u8]) -> Vec<u8> {
    octets
        .iter()
        .flat_map(|o| format!("%{o:02X}").into_bytes())
        .collect()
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

/// Every entry point that takes octets, asked of one text, in each way: alone, as a range of a
/// larger text, with a format made of no option and with the greatest limits.
fn every_entry_point(
    fragment: bool,
    text: &[u8],
) -> Vec<(&'static str, Result<JsonPointer, JsonPointerParserError>)> {
    let format = |bound: Option<u64>| {
        let builder = if fragment {
            JsonPointerFormat::builder().form(Form::Fragment)
        } else {
            JsonPointerFormat::builder()
        };
        let builder = bound.map_or(builder, |bound| builder.max_length(bound));
        builder.build().unwrap()
    };
    let bound = if fragment { 65536 } else { 8192 };
    let mut answers = vec![
        ("the plain read", read(fragment, text)),
        ("a format of no option", format(None).read(text)),
        ("a format at the bound", format(Some(bound)).read(text)),
        ("a vector", read(fragment, &text.to_vec())),
        (
            "a boxed slice",
            read(fragment, &text.to_vec().into_boxed_slice()),
        ),
        ("an array", read(fragment, &text.to_vec().as_slice())),
    ];
    // As a range of a larger text, with other octets on each side, which are faults too.
    for (before, after) in [
        (&b"\xFF"[..], &b"\xFF"[..]),
        (b"/\xC3\xA9", b"~"),
        (b"%", b"%"),
    ] {
        let mut larger = before.to_vec();
        larger.extend(text);
        larger.extend(after);
        let range = &larger[before.len()..before.len() + text.len()];
        answers.push(("a range of a larger text", read(fragment, range)));
        answers.push(("a format, a range", format(Some(bound)).read(range)));
    }
    answers
}

#[test]
fn octets_that_are_no_utf8_are_refused_by_every_entry_point_as_a_pointer() {
    for &(octets, fault) in KINDS {
        for before in BEFORE {
            let mut text = before.to_vec();
            text.extend(octets);
            for (entry, answer) in every_entry_point(false, &text) {
                match (fault, answer) {
                    (Some(at), Err(JsonPointerParserError::Syntax { reason, index, .. })) => {
                        assert_eq!(
                            (reason, index),
                            (Reason::Encoding, before.len() + at),
                            "{entry} {text:?}"
                        );
                    }
                    (None, Ok(_)) => {}
                    (None, Err(error)) => {
                        // Well-formed octets are no pointer where no slash leads them.
                        assert!(before.is_empty(), "{entry} {text:?} {error:?}");
                    }
                    (fault, answer) => panic!("{entry} {text:?}: expected {fault:?}, {answer:?}"),
                }
            }
            // Asked as a pointer's validity, too.
            assert_eq!(
                JsonPointerFormat::STANDARD.is_valid(&text),
                fault.is_none() && !before.is_empty(),
                "{text:?}"
            );
        }
    }
}

/// The octets are the fault as the last, and the faults come before the first slash: encoding
/// before the start.
#[test]
fn the_encoding_is_judged_before_the_start_and_the_escape() {
    for &(octets, fault) in KINDS {
        let Some(at) = fault else { continue };
        // No slash to begin, and a tilde that escapes nothing, both before and after the fault.
        for before in [&b"~"[..], b"/~", b"/~0~", b"x"] {
            let mut text = before.to_vec();
            text.extend(octets);
            text.push(b'~');
            match JsonPointerFormat::STANDARD.read(&text) {
                Err(JsonPointerParserError::Syntax { reason, index, .. }) => {
                    assert_eq!(
                        (reason, index),
                        (Reason::Encoding, before.len() + at),
                        "{text:?}"
                    );
                }
                other => panic!("{text:?}: {other:?}"),
            }
        }
    }
}

#[test]
fn octets_that_are_no_utf8_are_refused_in_a_fragment_where_they_are_encoded() {
    for &(octets, fault) in KINDS {
        for before in [&b"/"[..], b"/a/", b"/%7E0/", b"/%C3%A9/", b""] {
            let mut text = before.to_vec();
            text.extend(percent(octets));
            for (entry, answer) in every_entry_point(true, &text) {
                match (fault, answer) {
                    // The index is the `%` that writes the first octet of the sequence.
                    (Some(at), Err(JsonPointerParserError::Syntax { reason, index, .. })) => {
                        assert_eq!(
                            (reason, index),
                            (Reason::Encoding, before.len() + 3 * at),
                            "{entry} {text:?}"
                        );
                    }
                    (None, Ok(_)) => {}
                    (None, Err(_)) => assert!(before.is_empty(), "{entry} {text:?}"),
                    (fault, answer) => panic!("{entry} {text:?}: expected {fault:?}, {answer:?}"),
                }
            }
            assert_eq!(
                JsonPointerFormat::FRAGMENT.is_valid(&text),
                fault.is_none() && !before.is_empty()
            );
        }
    }
}

/// An octet beyond ASCII that is written raw in a fragment is a character that the grammar does
/// not hold, whether or not the octets are UTF-8, and it is judged before the encoding.
#[test]
fn octets_beyond_ascii_are_raw_characters_the_fragment_refuses() {
    for &(octets, _) in KINDS {
        let first = octets.iter().position(|&o| o >= 0x80).unwrap();
        for before in [&b"/"[..], b"/a/", b""] {
            let mut text = before.to_vec();
            text.extend(octets);
            for (entry, answer) in every_entry_point(true, &text) {
                match answer {
                    Err(JsonPointerParserError::Syntax { reason, index, .. }) => {
                        assert_eq!(
                            (reason, index),
                            (Reason::Character, before.len() + first),
                            "{entry} {text:?}"
                        );
                    }
                    other => panic!("{entry} {text:?}: {other:?}"),
                }
            }
        }
    }
}

/// Well-formed octets read as the text that they are, whole, and as one token with a character of
/// each length.
#[test]
fn well_formed_octets_read_as_their_text() {
    let text =
        "/a/\u{e9}/\u{20ac}/\u{1F600}/\u{7f}/\u{10ffff}/\u{80}/\u{7ff}/\u{800}/\u{ffff}/\u{10000}";
    let from_octets = JsonPointerFormat::STANDARD.read(text.as_bytes()).unwrap();
    assert_eq!(from_octets, JsonPointerFormat::STANDARD.read(text).unwrap());
    assert_eq!(from_octets.as_str().as_bytes(), text.as_bytes());
    let tokens: Vec<_> = from_octets.tokens().collect();
    assert_eq!(
        tokens,
        [
            "a",
            "\u{e9}",
            "\u{20ac}",
            "\u{1F600}",
            "\u{7f}",
            "\u{10ffff}",
            "\u{80}",
            "\u{7ff}",
            "\u{800}",
            "\u{ffff}",
            "\u{10000}"
        ]
    );
}
