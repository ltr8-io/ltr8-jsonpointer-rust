//! What a write is handed and what it leaves: the values a caller makes with no judging, a sink
//! that held text before, a write under every format the suite's options make, a write of a range
//! of a larger text, and an index and a count exact past characters of four octets and octets that
//! are no UTF-8.

mod random;

use ltr8_jsonpointer::{
    Constraint, Form, JsonPointer, JsonPointerFormat, JsonPointerParserError, Reason,
};
use random::Random;

/// The options of every format that a case of `pointer` or `fragment` makes, in the hub's suite at
/// ltr8-io/ltr8-jsonpointer `2c12bae`, as `min_length` and `max_length`, each asked in both forms.
/// Those below 0 no `u64` holds; those that make no format of a form are asked as such.
const SUITE_OPTIONS: [(Option<u64>, Option<u64>); 43] = [
    (None, None),
    (None, Some(0)),
    (None, Some(2)),
    (None, Some(3)),
    (None, Some(4)),
    (None, Some(5)),
    (None, Some(6)),
    (None, Some(9)),
    (None, Some(10)),
    (None, Some(11)),
    (None, Some(12)),
    (None, Some(13)),
    (None, Some(102)),
    (None, Some(103)),
    (None, Some(1025)),
    (None, Some(8192)),
    (None, Some(8193)),
    (None, Some(65536)),
    (None, Some(65537)),
    (Some(0), None),
    (Some(1), None),
    (Some(3), None),
    (Some(4), None),
    (Some(5), None),
    (Some(7), None),
    (Some(10), None),
    (Some(11), None),
    (Some(12), None),
    (Some(13), None),
    (Some(14), None),
    (Some(1024), None),
    (Some(1025), None),
    (Some(8192), None),
    (Some(8193), None),
    (Some(0), Some(0)),
    (Some(1), Some(0)),
    (Some(3), Some(2)),
    (Some(6), Some(6)),
    (Some(12), Some(12)),
    (Some(8192), Some(8192)),
    (Some(8193), Some(8193)),
    (Some(65536), Some(65536)),
    (Some(65537), Some(65537)),
];

fn made(form: Form, (min, max): (Option<u64>, Option<u64>)) -> Option<JsonPointerFormat> {
    let mut builder = JsonPointerFormat::builder().form(form);
    if let Some(min) = min {
        builder = builder.min_length(min);
    }
    if let Some(max) = max {
        builder = builder.max_length(max);
    }
    builder.build().ok()
}

/// Every format of the suite's options, in both forms.
fn suite_formats() -> Vec<JsonPointerFormat> {
    [Form::Text, Form::Fragment]
        .into_iter()
        .flat_map(|form| {
            SUITE_OPTIONS
                .into_iter()
                .filter_map(move |options| made(form, options))
        })
        .collect()
}

/// The text of tokens, spelled here by the RFC's two replacements and, for a fragment, by RFC 3986
/// section 2.1 over each octet, apart from the library's writer.
fn spelled(form: Form, tokens: &[String]) -> String {
    const ADMITTED: &[u8] =
        b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~!$&'()*+,;=:@/?";
    let mut text = String::new();
    for token in tokens {
        text.push('/');
        text.push_str(&token.replace('~', "~0").replace('/', "~1"));
    }
    if form == Form::Text {
        return text;
    }
    let mut fragment = String::new();
    for octet in text.bytes() {
        if ADMITTED.contains(&octet) {
            fragment.push(char::from(octet));
        } else {
            fragment.push_str(&format!("%{octet:02X}"));
        }
    }
    fragment
}

/// What a write of a text of this many code points answers under the format: the bound it breaks,
/// `min_length` first, with the count and the bound.
fn held(format: &JsonPointerFormat, count: u64) -> Result<(), (Constraint, u64, u64)> {
    if count < format.min_length() {
        Err((Constraint::MinLength, count, format.min_length()))
    } else if count > format.max_length() {
        Err((Constraint::MaxLength, count, format.max_length()))
    } else {
        Ok(())
    }
}

fn length(error: JsonPointerParserError) -> (Constraint, u64, u64) {
    match error {
        JsonPointerParserError::Length {
            constraint,
            count,
            bound,
            ..
        } => (constraint, count, bound),
        other => panic!("{other:?} is no refusal of a length"),
    }
}

const POOL: [&str; 16] = [
    "",
    "a",
    "~",
    "/",
    "~0",
    "%",
    "%2F",
    " ",
    "#",
    "\u{e9}",
    "\u{20ac}",
    "\u{1F600}",
    "\0",
    "\u{7f}",
    "a/b~c",
    "\u{10ffff}",
];

fn tokens(random: &mut Random) -> Vec<String> {
    (0..random.below(5))
        .map(|_| {
            (0..random.below(5))
                .map(|_| random.one_of(&POOL))
                .collect::<String>()
        })
        .collect()
}

/// Each write of a pointer and of its tokens, into a `String` and into a `Vec<u8>` that each held
/// text before, of which octets that are no UTF-8: what was there is kept, and a refused write
/// leaves the sink as it was given.
fn every_write(
    format: &JsonPointerFormat,
    tokens: &[String],
) -> Result<String, (Constraint, u64, u64)> {
    let pointer = JsonPointer::from_tokens(tokens);
    let mut answers = Vec::new();
    for by_parts in [false, true] {
        let mut text = String::from("held \u{1F600}");
        let mut bytes = b"held \xFF\xC3".to_vec();
        let (into_text, into_bytes) = if by_parts {
            (
                format.write_parts(&mut text, tokens),
                format.write_parts(&mut bytes, tokens),
            )
        } else {
            (
                format.write(&mut text, &pointer),
                format.write(&mut bytes, &pointer),
            )
        };
        let text = text
            .strip_prefix("held \u{1F600}")
            .expect("what the sink held is kept");
        let bytes = bytes
            .strip_prefix(b"held \xFF\xC3")
            .expect("what the sink held is kept");
        for (answer, appended) in [(into_text, text.as_bytes()), (into_bytes, bytes)] {
            answers.push(match answer {
                Ok(()) => Ok(String::from_utf8(appended.to_vec()).expect("UTF-8 appended")),
                Err(error) => {
                    assert!(appended.is_empty(), "a refused write appended");
                    Err(length(error))
                }
            });
        }
    }
    let first = answers[0].clone();
    assert!(answers.iter().all(|answer| *answer == first), "{answers:?}");
    assert_eq!(format.is_writable(&pointer), first.is_ok());
    assert_eq!(format.is_writable_parts(tokens), first.is_ok());
    first
}

/// Every format the suite's options make writes a value as the rule of a write says: the one
/// spelling, refused for the bound it breaks with its count and that bound, and read back by the
/// same format to the same tokens. The write of that spelling as given answers as its read.
#[test]
fn a_write_is_asked_under_every_format_of_the_suites_options() {
    let formats = suite_formats();
    // 32 of the 43 make a format of a pointer's text, and 38 of a fragment.
    assert_eq!(formats.len(), 70);
    let mut random = Random(0x0057_5249_5445);
    let (mut written, mut refused) = (0, 0);
    for _ in 0..1_500 {
        let tokens = tokens(&mut random);
        let pointer = JsonPointer::from_tokens(&tokens);
        for format in &formats {
            let spelling = spelled(format.form(), &tokens);
            let count = spelling.chars().count() as u64;
            let wanted = held(format, count).map(|()| spelling.clone());
            assert_eq!(
                every_write(format, &tokens),
                wanted,
                "{format:?} {tokens:?}"
            );
            match wanted {
                Ok(_) => {
                    written += 1;
                    assert_eq!(format.read(&spelling).as_ref(), Ok(&pointer));
                }
                Err(_) => refused += 1,
            }
            let mut as_given = String::from("held");
            let answer = format.write_str(&mut as_given, &spelling);
            assert_eq!(answer, format.read(&spelling).map(|_| ()));
            assert_eq!(format.is_writable_str(&spelling), answer.is_ok());
            assert_eq!(
                as_given,
                if answer.is_ok() {
                    format!("held{spelling}")
                } else {
                    "held".into()
                }
            );
        }
    }
    assert_eq!(written + refused, 1_500 * 70);
    assert!(written > 40_000 && refused > 25_000, "{written} {refused}");
}

/// The values a caller has with no judging, its type's defaults and the empty slice of tokens,
/// are written as the rule of a write says, under the default format and the suite's bounds.
#[test]
fn a_write_is_handed_the_default_values_and_answers_them() {
    assert_eq!(JsonPointerFormat::default(), JsonPointerFormat::STANDARD);
    assert_eq!(
        JsonPointerFormat::builder().build(),
        Ok(JsonPointerFormat::STANDARD)
    );
    assert_eq!(Form::default(), Form::Text);
    let empty = JsonPointer::default();
    assert_eq!(empty, JsonPointer::from_tokens(Vec::<String>::new()));
    for form in [Form::Text, Form::Fragment] {
        let plain = made(form, (None, None)).unwrap();
        let none: &[String] = &[];
        assert_eq!(every_write(&plain, none), Ok(String::new()));
        assert_eq!(every_write(&plain, &[String::new()]), Ok("/".into()));
        let at_least_one = made(form, (Some(1), None)).unwrap();
        assert_eq!(
            every_write(&at_least_one, none),
            Err((Constraint::MinLength, 0, 1))
        );
        let nothing = made(form, (None, Some(0))).unwrap();
        assert_eq!(every_write(&nothing, none), Ok(String::new()));
        assert_eq!(
            every_write(&nothing, &[String::new()]),
            Err((Constraint::MaxLength, 1, 0))
        );
        let mut sink = String::new();
        assert_eq!(
            at_least_one.write(&mut sink, &empty).map_err(length),
            Err((Constraint::MinLength, 0, 1))
        );
        assert_eq!(
            at_least_one.write_str(&mut sink, "").map_err(length),
            Err((Constraint::MinLength, 0, 1))
        );
        assert_eq!(nothing.write_str(&mut sink, ""), Ok(()));
        assert!(sink.is_empty());
    }
}

/// A sink keeps what it held, below its length before the call, through every write; a refused
/// write leaves it as it was given, its length and its contents.
#[test]
fn a_write_keeps_what_the_sink_held_and_a_refused_one_changes_nothing() {
    let mut random = Random(0x0000_5349_4E4B);
    let formats = suite_formats();
    for _ in 0..3_000 {
        let tokens = tokens(&mut random);
        let pointer = JsonPointer::from_tokens(&tokens);
        let format = formats[random.below(formats.len())];
        let held: String = (0..random.below(6)).map(|_| random.one_of(&POOL)).collect();
        let mut held_bytes = held.clone().into_bytes();
        held_bytes.extend(&[0xFF, 0x80][..random.below(3)]);
        for write in 0..3 {
            let mut text = held.clone();
            let mut bytes = held_bytes.clone();
            let spelling = spelled(format.form(), &tokens);
            let (into_text, into_bytes) = match write {
                0 => (
                    format.write(&mut text, &pointer),
                    format.write(&mut bytes, &pointer),
                ),
                1 => (
                    format.write_parts(&mut text, &tokens),
                    format.write_parts(&mut bytes, &tokens),
                ),
                _ => (
                    format.write_str(&mut text, &spelling),
                    format.write_str(&mut bytes, &spelling),
                ),
            };
            assert_eq!(into_text, into_bytes);
            assert!(text.starts_with(&held) && bytes.starts_with(&held_bytes));
            if into_text.is_err() {
                assert_eq!((text, bytes), (held.clone(), held_bytes.clone()));
            } else {
                assert_eq!(&text[held.len()..], spelling);
                assert_eq!(&bytes[held_bytes.len()..], spelling.as_bytes());
            }
        }
    }
}

/// A write of a text as given, of a range of a larger text, answers as the read of the same range:
/// the same text appended, or the same refusal, its index counted from the range's start.
#[test]
fn a_ranged_write_of_a_text_gives_the_reads_index_of_the_same_range() {
    let larger = "~x/\u{1F600}~2/\u{e9}%7E3#";
    let range = &larger[2..10];
    assert_eq!(range, "/\u{1F600}~2/");
    for format in [JsonPointerFormat::STANDARD, JsonPointerFormat::FRAGMENT] {
        assert_eq!(
            format.write_str(&mut String::new(), range),
            format.read(range).map(|_| ())
        );
    }
    // The `~` is the third code point of the range, at byte 5.
    let mut sink = String::new();
    let JsonPointerParserError::Syntax { reason, index, .. } = JsonPointerFormat::STANDARD
        .write_str(&mut sink, range)
        .unwrap_err()
    else {
        panic!("no syntax");
    };
    assert_eq!((reason, index), (Reason::Escape, 5));
    let mut random = Random(0x0052_414E_4745);
    let pieces = [
        "/",
        "~0",
        "~",
        "a",
        "\u{1F600}",
        "\u{e9}",
        "%7E",
        "%C3%A9",
        "%",
        "#",
        " ",
    ];
    for _ in 0..20_000 {
        let text: String = (0..random.below(10))
            .map(|_| random.one_of(&pieces))
            .collect();
        let bounds: Vec<usize> = (0..=text.len())
            .filter(|&at| text.is_char_boundary(at))
            .collect();
        let from = bounds[random.below(bounds.len())];
        let after: Vec<usize> = bounds.iter().copied().filter(|&to| to >= from).collect();
        let to = after[random.below(after.len())];
        let range = &text[from..to];
        for format in [
            JsonPointerFormat::STANDARD,
            JsonPointerFormat::FRAGMENT,
            made(Form::Text, (Some(2), Some(5))).unwrap(),
        ] {
            let mut sink = String::from("held");
            let answer = format.write_str(&mut sink, range);
            assert_eq!(answer, format.read(range).map(|_| ()), "{range:?}");
            assert_eq!(answer, format.read(range.as_bytes()).map(|_| ()));
            if answer.is_ok() {
                assert_eq!(sink, format!("held{range}"));
            } else {
                assert_eq!(sink, "held");
            }
        }
    }
}

/// An index counts bytes from the start of the text given, and a count the code points, each
/// maximal subpart of octets that are no UTF-8 one: exact, past a character of four octets and
/// past octets that are no UTF-8, through every read, the write of a text and a range of a larger
/// text. The suite's index of the same place is in code points, given beside each.
#[test]
fn an_index_and_a_count_are_exact_past_wide_characters_and_ill_formed_octets() {
    let short = |form, max| made(form, (None, Some(max))).unwrap();
    let long = |form, min| made(form, (Some(min), None)).unwrap();
    let syntax = |reason, index| Err::<(), _>((Some((reason, index)), None));
    let size = |constraint, count, bound| Err::<(), _>((None, Some((constraint, count, bound))));
    let table: [(JsonPointerFormat, &[u8], Result<(), _>); 12] = [
        // The `~` after U+1F600 is at code point 2, byte 5.
        (
            JsonPointerFormat::STANDARD,
            "/\u{1F600}~2".as_bytes(),
            syntax(Reason::Escape, 5),
        ),
        // A character cut short after U+1F600, at code point 2, byte 5.
        (
            JsonPointerFormat::STANDARD,
            b"/\xF0\x9F\x98\x80\xE2\x82",
            syntax(Reason::Encoding, 5),
        ),
        // An encoded surrogate after U+1F600 and U+00E9, at byte 7.
        (
            JsonPointerFormat::STANDARD,
            b"/\xF0\x9F\x98\x80\xC3\xA9\xED\xA0\x80",
            syntax(Reason::Encoding, 7),
        ),
        // In a fragment every unit agrees: the `%` of `%FF` after the four octets of U+1F600.
        (
            JsonPointerFormat::FRAGMENT,
            b"/%F0%9F%98%80%FF",
            syntax(Reason::Encoding, 13),
        ),
        // The grammar is judged before the encoding: the space after octets that are no UTF-8.
        (
            JsonPointerFormat::FRAGMENT,
            b"/%FF%E2%82 ",
            syntax(Reason::Character, 10),
        ),
        (
            JsonPointerFormat::FRAGMENT,
            b"/%F0%9F%98%80%7E2",
            syntax(Reason::Escape, 13),
        ),
        // `/`, U+1F600, `E2 82` and `FF`: four code points.
        (
            short(Form::Text, 3),
            b"/\xF0\x9F\x98\x80\xE2\x82\xFF",
            size(Constraint::MaxLength, 4, 3),
        ),
        // `ED A0 80` is three maximal subparts.
        (
            long(Form::Text, 10),
            b"/\xED\xA0\x80",
            size(Constraint::MinLength, 4, 10),
        ),
        (
            long(Form::Text, 3),
            "/\u{1F600}".as_bytes(),
            size(Constraint::MinLength, 2, 3),
        ),
        // A fragment counts as it is written: 13 code points.
        (
            short(Form::Fragment, 12),
            b"/%F0%9F%98%80",
            size(Constraint::MaxLength, 13, 12),
        ),
        // Octets beyond ASCII, which the grammar refuses, are counted first: four code points.
        (
            short(Form::Fragment, 3),
            b"/\xF0\x9F\x98\x80\xF0\x9F\x98\x80\xF0\x9F\x98\x80",
            size(Constraint::MaxLength, 4, 3),
        ),
        (
            long(Form::Fragment, 5),
            b"/\xFF\xFF",
            size(Constraint::MinLength, 3, 5),
        ),
    ];
    for (format, text, wanted) in table {
        let error = format.read(text).unwrap_err();
        let said = match error {
            JsonPointerParserError::Syntax { reason, index, .. } => (Some((reason, index)), None),
            other => (None, Some(length(other))),
        };
        assert_eq!(Err::<(), _>(said), wanted, "{text:?}");
        let mut larger = "\u{1F600}\u{e9}".as_bytes().to_vec();
        larger.extend(text);
        larger.extend(b"\xFF~");
        let range = &larger[6..6 + text.len()];
        assert_eq!(format.read(range).err(), Some(error));
        assert_eq!(format.read_str(text).err(), Some(error));
        assert_eq!(format.read_value(text, 0, |n, _| n + 1).err(), Some(error));
        if let Ok(text) = std::str::from_utf8(text) {
            assert_eq!(format.write_str(&mut String::new(), text), Err(error));
            assert_eq!(format.write_str(&mut Vec::new(), text), Err(error));
        }
    }
    // A write counts the text it would have written.
    let tokens = |token: &str| vec![token.to_owned()];
    assert_eq!(
        every_write(&short(Form::Text, 2), &tokens("\u{1F600}\u{1F600}")),
        Err((Constraint::MaxLength, 3, 2))
    );
    assert_eq!(
        every_write(&short(Form::Fragment, 12), &tokens("\u{1F600}")),
        Err((Constraint::MaxLength, 13, 12))
    );
    assert_eq!(
        every_write(&long(Form::Fragment, 14), &tokens("\u{1F600}")),
        Err((Constraint::MinLength, 13, 14))
    );
    assert_eq!(
        every_write(
            &short(Form::Fragment, 8192),
            &tokens(&"\u{1F600}".repeat(700))
        ),
        Err((Constraint::MaxLength, 8401, 8192))
    );
}

/// A write past `max_length` is refused with the whole count however long the value, and its check
/// answers false; the count is the text's whole length and not where the check stopped.
#[test]
fn a_write_far_past_its_bound_is_refused_with_its_whole_count() {
    let token = "\u{e9}".repeat(400_000);
    let pointer = JsonPointer::from_tokens([&token]);
    for (format, count) in [
        (JsonPointerFormat::STANDARD, 400_001),
        (JsonPointerFormat::FRAGMENT, 2_400_001),
        (
            made(Form::Fragment, (Some(65536), Some(65536))).unwrap(),
            2_400_001,
        ),
    ] {
        assert!(!format.is_writable(&pointer) && !format.is_writable_parts(&[&token]));
        let (constraint, counted, bound) =
            every_write(&format, std::slice::from_ref(&token)).unwrap_err();
        assert_eq!(
            (constraint, counted, bound),
            (Constraint::MaxLength, count, format.max_length())
        );
    }
    // Many empty tokens, each one code point, are counted alike.
    let many = vec![String::new(); 70_000];
    assert_eq!(
        every_write(&JsonPointerFormat::FRAGMENT, &many),
        Err((Constraint::MaxLength, 70_000, 8192))
    );
}

/// A token that counts how often its text is asked for.
struct Counted<'c>(&'c std::cell::Cell<usize>);

impl AsRef<str> for Counted<'_> {
    fn as_ref(&self) -> &str {
        self.0.set(self.0.get() + 1);
        "a"
    }
}

/// A check of tokens counts no further than past `max_length`, so that its cost is bounded by the
/// format and not by the caller's value; a refused write counts them all again, for its count.
#[test]
fn a_check_of_tokens_counts_no_further_than_past_its_bound() {
    let asked = std::cell::Cell::new(0);
    let tokens: Vec<Counted<'_>> = (0..1_000_000).map(|_| Counted(&asked)).collect();
    // Each token is `/a`, two code points, so the 513th passes 1,024.
    assert!(!JsonPointerFormat::STANDARD.is_writable_parts(&tokens));
    assert_eq!(asked.get(), 513);
    asked.set(0);
    let error = JsonPointerFormat::STANDARD
        .write_parts(&mut String::new(), &tokens)
        .unwrap_err();
    assert_eq!(length(error), (Constraint::MaxLength, 2_000_000, 1024));
    assert_eq!(asked.get(), 513 + 1_000_000);
    asked.set(0);
    assert!(JsonPointerFormat::STANDARD.is_writable_parts(&tokens[..512]));
    assert_eq!(asked.get(), 512);
}
