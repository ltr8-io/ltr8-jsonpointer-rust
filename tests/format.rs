//! A format's reads and writes, each of a text, of octets and of a slice, their quiet forms and
//! their checks, a caller's own error, and the write rule.

mod random;

use ltr8_jsonpointer::{
    Constraint, Form, JsonPointer, JsonPointerFormat, JsonPointerParserError, Reason,
};
use random::Random;

/// The characters a generated token or text is made of: those of the grammar, those it escapes,
/// and characters of two, three and four octets.
const CHARACTERS: [&str; 12] = [
    "a",
    "/",
    "~",
    "0",
    "1",
    "%",
    "#",
    " ",
    "\u{e9}",
    "\u{20ac}",
    "\u{1F600}",
    "Z",
];

fn token(random: &mut Random, most: usize) -> String {
    (0..random.below(most + 1))
        .map(|_| random.one_of(&CHARACTERS))
        .collect()
}

fn text(random: &mut Random, most: usize) -> Vec<u8> {
    let mut text: Vec<u8> = Vec::new();
    for _ in 0..random.below(most + 1) {
        if random.below(8) == 0 {
            text.push(random.one_of(&[0x80, 0xC3, 0xE2, 0xF0, 0xFF]));
        } else {
            text.extend(random.one_of(&CHARACTERS).as_bytes());
        }
    }
    text
}

/// The error of a syntax refusal. A program cannot make one, so it is found by a read that gives
/// it.
fn syntax(reason: Reason, index: usize) -> JsonPointerParserError {
    let text: &[u8] = match (reason, index) {
        (Reason::Start, 0) => b"a",
        (Reason::Escape, 2) => b"/a~2",
        (Reason::Encoding, 2) => b"/a\xFF",
        _ => panic!("no text of {reason:?} at {index}"),
    };
    JsonPointerFormat::STANDARD.read(text).unwrap_err()
}

fn fragment(min: u64, max: u64) -> JsonPointerFormat {
    JsonPointerFormat::builder()
        .form(Form::Fragment)
        .min_length(min)
        .max_length(max)
        .build()
        .unwrap()
}

/// Each read of a text, of its octets and of a slice of a larger text answers alike, and an index
/// counts from the start of what is given.
#[test]
fn every_read_of_a_text_octets_and_a_slice_answers_alike() {
    let format = JsonPointerFormat::STANDARD;
    let expected = JsonPointer::from_tokens(["a/b", "\u{e9}"]);
    let text = "/a~1b/\u{e9}";
    let larger = format!("xx{text}yy");
    let slice = &larger[2..2 + text.len()];
    assert_eq!(format.read(text), Ok(expected.clone()));
    assert_eq!(format.read(text.as_bytes()), Ok(expected.clone()));
    assert_eq!(format.read(&text.to_owned()), Ok(expected.clone()));
    assert_eq!(format.read(slice), Ok(expected.clone()));
    assert_eq!(
        format.read(&larger.as_bytes()[2..2 + text.len()]),
        Ok(expected.clone())
    );
    assert_eq!(format.try_read(slice), Some(expected));
    let larger = "~~/ok/a~2";
    let JsonPointerParserError::Syntax { reason, index, .. } =
        format.read(&larger[2..]).unwrap_err()
    else {
        panic!("no syntax");
    };
    assert_eq!((reason, index), (Reason::Escape, 5));
    assert_eq!(format.try_read(&larger[2..]), None);
    assert!(!format.is_valid(&larger[2..]) && format.is_valid(&larger[2..6]));
}

/// The text as given is answered borrowed: the same bytes of the caller's text, not a copy.
#[test]
fn the_text_as_given_is_the_callers_own() {
    for (format, text) in [
        (JsonPointerFormat::STANDARD, "/a~0b/\u{1F600}"),
        (JsonPointerFormat::FRAGMENT, "/a%7E0b/%F0%9F%98%80"),
    ] {
        let read = format.read_str(text).unwrap();
        assert!(core::ptr::eq(read, text));
        let read = format.try_read_str(text.as_bytes()).unwrap();
        assert!(core::ptr::eq(read.as_bytes(), text.as_bytes()));
        let cut = &text.as_bytes()[..text.len() - 1];
        assert_eq!(format.read_str(cut).err(), format.read(cut).err());
    }
    assert_eq!(
        JsonPointerFormat::STANDARD.read_str(b"/a\xFF"),
        Err(syntax(Reason::Encoding, 2))
    );
    assert_eq!(JsonPointerFormat::STANDARD.try_read_str("a"), None);
}

/// The fold is handed each token decoded, in order, once, and never for a text refused.
#[test]
fn the_fold_is_handed_each_token_once_in_order() {
    let tokens = |format: JsonPointerFormat, text: &str| {
        format.read_value(text, Vec::new(), |mut all, token| {
            all.push(token.to_owned());
            all
        })
    };
    assert_eq!(tokens(JsonPointerFormat::STANDARD, ""), Ok(Vec::new()));
    assert_eq!(
        tokens(JsonPointerFormat::STANDARD, "/"),
        Ok(vec![String::new()])
    );
    assert_eq!(
        tokens(JsonPointerFormat::STANDARD, "/a~1b//m~0n/~01"),
        Ok(vec!["a/b".into(), String::new(), "m~n".into(), "~1".into()])
    );
    assert_eq!(
        tokens(JsonPointerFormat::FRAGMENT, "/a%2Fb/%7E1/%C3%A9"),
        Ok(vec!["a".into(), "b".into(), "/".into(), "\u{e9}".into()])
    );
    assert_eq!(
        tokens(JsonPointerFormat::FRAGMENT, "/a~1b/c"),
        Ok(vec!["a/b".into(), "c".into()])
    );
    let mut called = 0;
    let refused = JsonPointerFormat::STANDARD.read_value("/a/b~", 0, |count, _| {
        called += 1;
        count + 1
    });
    assert_eq!(
        refused,
        Err(JsonPointerFormat::STANDARD.read("/a/b~").unwrap_err())
    );
    let quiet = JsonPointerFormat::STANDARD.try_read_value("/a/b~", 0, |count, _| {
        called += 1;
        count + 1
    });
    assert_eq!((quiet, called), (None, 0));
    // A token with no escape is borrowed from the text itself.
    let text = "/abc/d~0";
    let borrowed = JsonPointerFormat::STANDARD
        .read_value(text, Vec::new(), |mut all, token| {
            all.push(core::ptr::eq(token.as_ptr(), text[1..].as_ptr()));
            all
        })
        .unwrap();
    assert_eq!(borrowed, [true, false]);
}

/// The fold of a fragment is handed, token by token, the tokens its read makes: a separator
/// written as `/` or as `%2F` of either case, and an escape written as itself or encoded, in part
/// or whole. It refuses exactly where the read does, with the same error.
#[test]
fn the_fold_of_a_fragment_is_handed_the_tokens_its_read_makes() {
    let pieces = [
        "/", "%2F", "%2f", "a", "~0", "~1", "%7E0", "%7e1", "~%30", "%7E%31", "%C3%A9", "%41",
        "%25", "-", "~", "%7E", "%C3", "%",
    ];
    let mut random = Random(0x0000_464F_4C44);
    let (mut read, mut refused) = (0, 0);
    for _ in 0..30_000 {
        let text: String = (0..random.below(7))
            .map(|_| random.one_of(&pieces))
            .collect();
        let folded = JsonPointerFormat::FRAGMENT.read_value(&text, Vec::new(), |mut all, token| {
            all.push(token.to_owned());
            all
        });
        let tokens = JsonPointerFormat::FRAGMENT
            .read(&text)
            .map(|pointer| pointer.tokens().map(|t| t.into_owned()).collect::<Vec<_>>());
        assert_eq!(folded, tokens, "{text}");
        if folded.is_ok() {
            read += 1;
        } else {
            refused += 1;
        }
    }
    assert!(read > 5_000 && refused > 5_000, "{read} {refused}");
}

/// A pointer is written in the form, into a text and into octets alike, after what the sink held.
#[test]
fn a_pointer_is_written_in_the_form_into_a_text_or_octets() {
    let pointer = JsonPointer::from_tokens(["c%d", "e^f", "\u{e9}", "a/b~"]);
    for (format, written) in [
        (JsonPointerFormat::STANDARD, "/c%d/e^f/\u{e9}/a~1b~0"),
        (JsonPointerFormat::FRAGMENT, "/c%25d/e%5Ef/%C3%A9/a~1b~0"),
    ] {
        let mut text = String::from(">");
        let mut octets = b">".to_vec();
        format.write(&mut text, &pointer).unwrap();
        format.write(&mut octets, &pointer).unwrap();
        assert_eq!(text, format!(">{written}"));
        assert_eq!(octets, format!(">{written}").into_bytes());
        let (mut by_parts, mut by_parts_octets) = (String::new(), Vec::new());
        let tokens = ["c%d", "e^f", "\u{e9}", "a/b~"];
        format.write_parts(&mut by_parts, &tokens).unwrap();
        format
            .write_parts(&mut by_parts_octets, &tokens.map(String::from))
            .unwrap();
        assert_eq!(by_parts, written);
        assert_eq!(by_parts_octets, written.as_bytes());
        assert!(format.is_writable(&pointer) && format.is_writable_parts(&tokens));
        // What is written reads back to the same pointer.
        assert_eq!(format.read(&text[1..]), Ok(pointer.clone()));
    }
    let mut empty = String::new();
    JsonPointerFormat::FRAGMENT
        .write(&mut empty, &JsonPointer::default())
        .unwrap();
    JsonPointerFormat::STANDARD
        .write_parts(&mut empty, &[] as &[&str])
        .unwrap();
    assert_eq!(empty, "");
}

/// A write is held to the format's bounds by the length of what it would append, and a refused
/// write appends nothing.
#[test]
fn a_write_is_held_to_the_bounds_and_a_refused_one_writes_nothing() {
    let long = JsonPointer::from_tokens(["a".repeat(1023)]);
    let longer = JsonPointer::from_tokens(["a".repeat(1024)]);
    let mut sink = String::from("kept");
    assert_eq!(JsonPointerFormat::STANDARD.write(&mut sink, &long), Ok(()));
    let refused = JsonPointerFormat::STANDARD.write(&mut sink, &longer);
    let JsonPointerParserError::Length {
        constraint,
        count,
        bound,
        ..
    } = refused.unwrap_err()
    else {
        panic!("no length");
    };
    assert_eq!(
        (constraint, count, bound),
        (Constraint::MaxLength, 1025, 1024)
    );
    assert_eq!(sink.len(), 4 + 1024);
    assert!(!JsonPointerFormat::STANDARD.is_writable(&longer));
    // A fragment counts its encodings: one `\u{e9}` is six.
    let short = fragment(7, 8192);
    let pointer = JsonPointer::from_tokens(["\u{e9}"]);
    let mut octets = Vec::new();
    let refused = short
        .write(&mut octets, &JsonPointer::from_tokens(["ab"]))
        .unwrap_err();
    let JsonPointerParserError::Length {
        constraint,
        count,
        bound,
        ..
    } = refused
    else {
        panic!("no length");
    };
    assert_eq!((constraint, count, bound), (Constraint::MinLength, 3, 7));
    assert!(octets.is_empty());
    short.write(&mut octets, &pointer).unwrap();
    assert_eq!(octets, b"/%C3%A9");
    assert!(!short.is_writable_parts(&["ab"]) && short.is_writable_parts(&["\u{e9}"]));
    let refused = short.write_parts(&mut octets, &["ab"]);
    assert!(matches!(
        refused,
        Err(JsonPointerParserError::Length { count: 3, .. })
    ));
    assert_eq!(octets, b"/%C3%A9");
}

/// The text as given is written as it is where it is read, and refused as its read refuses it,
/// the index into the text given.
#[test]
fn the_text_as_given_is_written_where_it_is_read() {
    let mut sink = String::from("x");
    JsonPointerFormat::FRAGMENT
        .write_str(&mut sink, "/%41%41")
        .unwrap();
    assert_eq!(sink, "x/%41%41");
    assert_eq!(
        JsonPointerFormat::STANDARD.write_str(&mut sink, "/a~2"),
        Err(syntax(Reason::Escape, 2))
    );
    let refused = fragment(0, 3).write_str(&mut sink, "/abcd").unwrap_err();
    assert_eq!(refused, fragment(0, 3).read("/abcd").unwrap_err());
    assert_eq!(sink, "x/%41%41");
    assert!(!JsonPointerFormat::STANDARD.is_writable_str("a"));
    assert!(fragment(0, 3).is_writable_str("/ab"));
}

/// The write rule: what a format reads it writes, to a text that reads back to an equal pointer,
/// for every option but a bound on the length, which judges the spelling. The one exception is
/// held to exactly that: a fragment read at a length its write's spelling is not.
#[test]
fn what_a_format_reads_it_writes_but_where_a_length_judges_the_spelling() {
    let formats = [
        JsonPointerFormat::STANDARD,
        JsonPointerFormat::FRAGMENT,
        JsonPointerFormat::builder()
            .min_length(3)
            .max_length(12)
            .build()
            .unwrap(),
        fragment(4, 20),
    ];
    let mut random = Random(0x5EED_F0E3);
    let (mut written, mut excepted) = (0, 0);
    for _ in 0..20_000 {
        let count = random.below(4);
        let tokens: Vec<String> = (0..count).map(|_| token(&mut random, 6)).collect();
        let pointer = JsonPointer::from_tokens(&tokens);
        for format in formats {
            let mut text = String::new();
            match format.write(&mut text, &pointer) {
                Ok(()) => {
                    written += 1;
                    assert_eq!(format.read(&text), Ok(pointer.clone()), "{text}");
                    assert!(format.is_writable(&pointer));
                }
                Err(JsonPointerParserError::Length { .. }) => {
                    assert!(text.is_empty() && !format.is_writable(&pointer));
                    // The spelling it would write is one its read refuses for the same bound.
                    let mut spelled = String::new();
                    let widest = JsonPointerFormat::builder()
                        .form(format.form())
                        .max_length(if format.form() == Form::Text {
                            8192
                        } else {
                            65536
                        })
                        .build()
                        .unwrap();
                    widest.write(&mut spelled, &pointer).unwrap();
                    assert_eq!(
                        format.write(&mut String::new(), &pointer),
                        format.read(&spelled).map(|_| ())
                    );
                    excepted += 1;
                }
                Err(other) => panic!("{other:?}"),
            }
        }
    }
    assert!(written > 40_000 && excepted > 5_000, "{written} {excepted}");
    // A text read within the bounds whose write is not: `/%41%41` is seven code points as read,
    // and `/AA` three as written.
    let at_least = fragment(7, 8192);
    let pointer = at_least.read("/%41%41").unwrap();
    assert!(!at_least.is_writable(&pointer));
    assert!(at_least.is_writable_str("/%41%41"));
}

/// A caller makes its own error from the library's at the call, where it holds the very text it
/// gave and the format, and the library's error holds none of either.
#[test]
fn a_caller_makes_its_own_error_holding_its_own_text() {
    #[derive(Debug)]
    struct Mine<'t> {
        text: &'t str,
        max: u64,
        error: JsonPointerParserError,
    }
    let format = JsonPointerFormat::builder().max_length(4).build().unwrap();
    let read = |text: &'static str| {
        format.read(text).map_err(|error| Mine {
            text,
            max: format.max_length(),
            error,
        })
    };
    let text: &'static str = "/abcd";
    let mine = read(text).unwrap_err();
    assert!(core::ptr::eq(mine.text, text));
    assert_eq!(mine.max, 4);
    assert!(matches!(
        mine.error,
        JsonPointerParserError::Length {
            constraint: Constraint::MaxLength,
            count: 5,
            bound: 4,
            ..
        }
    ));
    // The caller's function is called for a text refused, and never for one read.
    let mut called = 0;
    let _ = format.read("/a").map_err(|_| called += 1);
    let _ = format.read(text).map_err(|_| called += 1);
    assert_eq!(called, 1);
}

/// A format holds nothing of what it read: one format read from many threads at once answers each
/// as it answers alone, and is the same value after.
#[test]
fn a_format_is_shared_between_threads_and_does_not_change() {
    static WIDE: JsonPointerFormat = match JsonPointerFormat::builder().max_length(8192).build() {
        Ok(format) => format,
        Err(_) => panic!("no format"),
    };
    let before = WIDE;
    std::thread::scope(|scope| {
        for seed in 0..4_u64 {
            scope.spawn(move || {
                let mut random = Random(seed);
                for _ in 0..2_000 {
                    let text = text(&mut random, 12);
                    assert_eq!(WIDE.read(&text), WIDE.read(text.as_slice()));
                    assert_eq!(WIDE.is_valid(&text), WIDE.try_read(&text).is_some());
                }
            });
        }
    });
    assert_eq!(WIDE, before);
}
