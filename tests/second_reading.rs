//! An independent check: random and short texts, fragments and tokens against a second reading,
//! written another way, and the text written read back among them.
//!
//! The library walks the bytes once for each layer and never holds the octets of a fragment. The
//! second reading decodes the whole text to a vector first, with the byte that writes each octet,
//! takes the host's UTF-8 decoder for the encoding, and finds a token's escapes by searching the
//! text. Its tokens are made the way the RFC says, by two replacements. Its writers join strings.
//! Neither shares a line with the library.

mod random;

use ltr8_jsonpointer::{
    Constraint, Form, JsonPointer, JsonPointerFormat, JsonPointerParserError, Reason, array_index,
    is_after_last, is_array_index,
};
use random::Random;

/// What the second reading says of a text.
#[derive(Debug, PartialEq)]
enum Expected {
    Tokens(Vec<String>),
    Refused(Reason, usize),
    TooShort,
    TooLong,
}

const ALLOWED: &str =
    "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~!$&'()*+,;=:@/?";
const HEX: &str = "0123456789abcdefABCDEF";

/// The pointer's text read as RFC 6901 section 3 says, from a string that is UTF-8 already.
fn second_pointer(octets: &[u8], source: &[usize]) -> Result<Vec<String>, (Reason, usize)> {
    let text = match std::str::from_utf8(octets) {
        Ok(text) => text,
        Err(error) => return Err((Reason::Encoding, source[error.valid_up_to()])),
    };
    if !text.is_empty() && !text.starts_with('/') {
        return Err((Reason::Start, 0));
    }
    if let Some((at, _)) = text
        .match_indices('~')
        .find(|(at, _)| !text[at + 1..].starts_with(['0', '1']))
    {
        return Err((Reason::Escape, source[at]));
    }
    if text.is_empty() {
        return Ok(Vec::new());
    }
    Ok(text[1..]
        .split('/')
        .map(|token| token.replace("~1", "/").replace("~0", "~"))
        .collect())
}

fn second_read(fragment: bool, text: &[u8], min: Option<usize>, max: Option<usize>) -> Expected {
    let max = max.unwrap_or(if fragment { 8192 } else { 1024 });
    // The length is of code points. The host's lossy decoder writes one U+FFFD for each maximal
    // subpart of octets that are no UTF-8, which is how section 3.9 of Unicode counts them.
    let points = String::from_utf8_lossy(text).chars().count();
    if min.is_some_and(|min| points < min) {
        return Expected::TooShort;
    }
    if points > max {
        return Expected::TooLong;
    }
    if !fragment {
        let source: Vec<usize> = (0..=text.len()).collect();
        return match second_pointer(text, &source) {
            Ok(tokens) => Expected::Tokens(tokens),
            Err((reason, at)) => Expected::Refused(reason, at),
        };
    }
    // The first byte that the grammar refuses, and the first `%` without two digits.
    let character = text
        .iter()
        .position(|&b| b != b'%' && !(b < 0x80 && ALLOWED.contains(char::from(b))));
    let percent = (0..text.len()).find(|&at| {
        text[at] == b'%'
            && !(at + 2 < text.len()
                && HEX.contains(char::from(text[at + 1]))
                && HEX.contains(char::from(text[at + 2])))
    });
    match (character, percent) {
        (Some(c), Some(p)) if p < c => return Expected::Refused(Reason::Percent, p),
        (Some(c), _) => return Expected::Refused(Reason::Character, c),
        (None, Some(p)) => return Expected::Refused(Reason::Percent, p),
        (None, None) => {}
    }
    // Every octet, with the byte that writes it.
    let mut octets = Vec::new();
    let mut source = Vec::new();
    let mut at = 0;
    while at < text.len() {
        source.push(at);
        if text[at] == b'%' {
            let pair = std::str::from_utf8(&text[at + 1..at + 3]).unwrap();
            octets.push(u8::from_str_radix(pair, 16).unwrap());
            at += 3;
        } else {
            octets.push(text[at]);
            at += 1;
        }
    }
    source.push(text.len());
    match second_pointer(&octets, &source) {
        Ok(tokens) => Expected::Tokens(tokens),
        Err((reason, at)) => Expected::Refused(reason, at),
    }
}

/// What the library says, in the same terms.
fn said(answer: Result<JsonPointer, JsonPointerParserError>) -> Expected {
    match answer {
        Ok(pointer) => Expected::Tokens(pointer.tokens().map(|t| t.into_owned()).collect()),
        Err(JsonPointerParserError::Syntax { reason, index, .. }) => {
            Expected::Refused(reason, index)
        }
        Err(JsonPointerParserError::Length {
            constraint: Constraint::MinLength,
            ..
        }) => Expected::TooShort,
        Err(JsonPointerParserError::Length {
            constraint: Constraint::MaxLength,
            ..
        }) => Expected::TooLong,
        Err(other) => panic!("{other:?}"),
    }
}

/// The second writers: a pointer's text by joining, a fragment by formatting each octet.
fn second_pointer_text(tokens: &[String]) -> String {
    tokens
        .iter()
        .map(|token| "/".to_owned() + &token.replace('~', "~0").replace('/', "~1"))
        .collect()
}

fn second_fragment_text(tokens: &[String]) -> String {
    second_pointer_text(tokens)
        .bytes()
        .map(|octet| {
            if octet < 0x80 && ALLOWED.contains(char::from(octet)) {
                char::from(octet).to_string()
            } else {
                format!("%{octet:02X}")
            }
        })
        .collect()
}

/// Asks the library of the text, through each read it has, and holds each answer to the second
/// reading. An accepted text is written and read back.
fn same(fragment: bool, text: &[u8], min: Option<usize>, max: Option<usize>) {
    let expected = second_read(fragment, text, min, max);
    let mut builder = if fragment {
        JsonPointerFormat::builder().form(Form::Fragment)
    } else {
        JsonPointerFormat::builder()
    };
    if let Some(min) = min {
        builder = builder.min_length(min as u64);
    }
    if let Some(max) = max {
        builder = builder.max_length(max as u64);
    }
    let Ok(format) = builder.build() else {
        // Options that admit nothing make no format, which the second reading has no word on.
        return;
    };
    assert_eq!(
        said(format.read(text)),
        expected,
        "{text:?} {min:?} {max:?}"
    );
    assert_eq!(
        format.is_valid(text),
        matches!(expected, Expected::Tokens(_)),
        "{text:?}"
    );
    if min.is_none() && max.is_none() {
        let plain = if fragment {
            JsonPointerFormat::FRAGMENT.read(text)
        } else {
            JsonPointerFormat::STANDARD.read(text)
        };
        assert_eq!(said(plain), expected, "{text:?}");
    }
    let Expected::Tokens(tokens) = expected else {
        return;
    };
    // The written text, read back, is the pointer, and the second writer writes the same.
    let pointer = JsonPointer::from_tokens(&tokens);
    assert_eq!(pointer.as_str(), second_pointer_text(&tokens));
    assert_eq!(pointer.to_fragment(), second_fragment_text(&tokens));
    let wide = |fragment: bool| {
        let builder = if fragment {
            JsonPointerFormat::builder()
                .form(Form::Fragment)
                .max_length(65536)
        } else {
            JsonPointerFormat::builder().max_length(8192)
        };
        builder.build().unwrap()
    };
    assert_eq!(wide(false).read(pointer.as_str()).as_ref(), Ok(&pointer));
    assert_eq!(
        wide(true).read(&pointer.to_fragment()).as_ref(),
        Ok(&pointer)
    );
    assert_eq!(pointer.tokens().collect::<Vec<_>>(), tokens);
    // The text read and written is the text, for a pointer: it has one text.
    if !fragment {
        assert_eq!(pointer.as_str().as_bytes(), text);
    }
}

/// Pieces that a random text is made of: the characters of the grammar, escapes written whole and
/// in part, a percent-encoded octet of each kind, and octets that are no UTF-8.
const PIECES: &[&[u8]] = &[
    b"/",
    b"/",
    b"/",
    b"~",
    b"~0",
    b"~1",
    b"~2",
    b"0",
    b"1",
    b"a",
    b"b",
    b"%",
    b"%2F",
    b"%2f",
    b"%7E",
    b"%7e",
    b"%30",
    b"%31",
    b"%25",
    b"%4",
    b"%G0",
    b"%C3%A9",
    b"%C3",
    b"%A9",
    b"%E2%82",
    b"%F0%9F%98%80",
    b"%ED%A0%80",
    b"%FF",
    b"%C0%80",
    b" ",
    b"#",
    b"[",
    b"\xC3\xA9",
    b"-",
    b"?",
    b".",
    b"=",
    b"\xF0\x9F\x98\x80",
    b"\xE2\x82",
    b"\xC3",
    b"\xA9",
    b"\xED\xA0\x80",
    b"\xFF",
    b"\xF4\x90\x80\x80",
    b"\xC0\x80",
    b"\xF5",
    b"\xE0\x80\x80",
    b"\x00",
    b"\x7F",
];

fn random_text(random: &mut Random) -> Vec<u8> {
    let mut text = Vec::new();
    for _ in 0..random.below(14) {
        // One in eight is any octet at all, and a fifth begin with a slash as a pointer does.
        if random.below(8) == 0 {
            text.push(random.next() as u8);
        } else {
            text.extend_from_slice(random.one_of(PIECES));
        }
    }
    if random.below(5) < 4 && text.first() != Some(&b'/') {
        text.insert(0, b'/');
    }
    text
}

#[test]
fn random_texts_are_read_as_a_second_reading_reads_them() {
    let mut random = Random(0x6A50_4F49_4E54);
    let mut accepted = [0, 0];
    for _ in 0..200_000 {
        let text = random_text(&mut random);
        for fragment in [false, true] {
            // Most texts are read with no option, and some are limited at or near their length.
            let (min, max) = match random.below(6) {
                0 => (Some(random.below(text.len() + 3)), None),
                1 => (None, Some(random.below(text.len() + 3))),
                2 => (
                    Some(random.below(text.len() + 2)),
                    Some(random.below(text.len() + 3)),
                ),
                _ => (None, None),
            };
            same(fragment, &text, min, max);
            if min.is_none()
                && max.is_none()
                && second_read(fragment, &text, None, None) != Expected::TooLong
            {
                accepted[usize::from(fragment)] += usize::from(matches!(
                    second_read(fragment, &text, None, None),
                    Expected::Tokens(_)
                ));
            }
        }
    }
    // The texts are read, and not all refused.
    assert!(accepted[0] > 10_000 && accepted[1] > 10_000, "{accepted:?}");
}

/// Every text of up to four bytes of these, which are each kind of byte that the grammars tell
/// apart.
#[test]
fn every_short_text_is_read_as_a_second_reading_reads_it() {
    let alphabet: &[u8] = b"/~01a%2F7E# \xC3\xA9\xE2\x82\xFF\xED";
    let mut count = 0;
    let mut text = Vec::new();
    fn walk(alphabet: &[u8], text: &mut Vec<u8>, left: usize, count: &mut usize) {
        for fragment in [false, true] {
            same(fragment, text, None, None);
        }
        *count += 1;
        if left == 0 {
            return;
        }
        for &byte in alphabet {
            text.push(byte);
            walk(alphabet, text, left - 1, count);
            text.pop();
        }
    }
    walk(alphabet, &mut text, 4, &mut count);
    assert!(count > 100_000, "{count}");
}

/// A token is judged as section 4's `array-index`, whose value is held to 2^53 - 1.
const TOKEN_PIECES: &[&str] = &[
    "0",
    "0",
    "1",
    "2",
    "5",
    "7",
    "9",
    "00",
    "-",
    "+",
    "1e3",
    "0x1",
    " ",
    "\u{663}",
    "\u{ff11}",
    "\u{e9}",
    ".",
    "a",
    "\0",
    "~",
    "9007199254740991",
    "9007199254740992",
    "18446744073709551616",
    "340282366920938463463374607431768211456",
];

#[test]
fn random_tokens_are_judged_as_a_second_reading_judges_them() {
    let mut random = Random(0x544F_4B45_4E53);
    let (mut indexes, mut valued) = (0, 0);
    for _ in 0..200_000 {
        let mut token = String::new();
        for _ in 0..random.below(5) {
            token.push_str(random.one_of(TOKEN_PIECES));
        }
        let digits = !token.is_empty() && token.chars().all(|c| c.is_ascii_digit());
        let index = token == "0" || (digits && !token.starts_with('0'));
        assert_eq!(is_array_index(&token), index, "{token:?}");
        // A value has at most 16 digits, and then at most 2^53 - 1.
        let value = if index && token.len() <= 16 {
            token
                .parse::<u64>()
                .ok()
                .filter(|&n| n <= 9_007_199_254_740_991)
        } else {
            None
        };
        assert_eq!(array_index(&token), value, "{token:?}");
        assert_eq!(is_after_last(&token), token == "-", "{token:?}");
        indexes += usize::from(index);
        valued += usize::from(value.is_some());
    }
    assert!(indexes > 20_000 && valued > 10_000, "{indexes} {valued}");
}

/// Random tokens, written and read back: as a pointer and as a fragment, whatever they hold.
#[test]
fn random_tokens_are_written_and_read_back() {
    let mut random = Random(0x5752_4954_4553);
    let pool = [
        "",
        "a",
        "~",
        "/",
        "~0",
        "~1",
        "~01",
        "%",
        "%2F",
        "#",
        " ",
        "\u{e9}",
        "\u{1F600}",
        "\0",
        "\u{7f}",
        "\n",
        "a/b~c",
        "\u{fffd}",
        "\u{10ffff}",
    ];
    for _ in 0..50_000 {
        let tokens: Vec<String> = (0..random.below(6))
            .map(|_| {
                (0..random.below(4))
                    .map(|_| random.one_of(&pool))
                    .collect::<String>()
            })
            .collect();
        let pointer = JsonPointer::from_tokens(&tokens);
        assert_eq!(pointer.as_str(), second_pointer_text(&tokens));
        assert_eq!(pointer.to_fragment(), second_fragment_text(&tokens));
        assert_eq!(pointer.tokens().collect::<Vec<_>>(), tokens);
        let wide = |fragment: bool| {
            if fragment {
                JsonPointerFormat::builder()
                    .form(Form::Fragment)
                    .max_length(65536)
            } else {
                JsonPointerFormat::builder().max_length(8192)
            }
            .build()
            .unwrap()
        };
        assert_eq!(wide(false).read(pointer.as_str()).as_ref(), Ok(&pointer));
        assert_eq!(
            wide(true).read(&pointer.to_fragment()).as_ref(),
            Ok(&pointer)
        );
        // Each token is appended to its parent as `child` appends it.
        let mut built = JsonPointer::default();
        for token in &tokens {
            built = built.child(token);
        }
        assert_eq!(built, pointer);
    }
}
