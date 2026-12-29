//! The pointer as a value: its tokens, its parent and children, its equality, and its texts.

use std::collections::HashSet;
use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};

use ltr8_jsonpointer::{JsonPointer, JsonPointerFormat};

fn read(text: &str) -> JsonPointer {
    JsonPointerFormat::STANDARD.read(text).expect(text)
}

fn tokens(pointer: &JsonPointer) -> Vec<String> {
    pointer.tokens().map(|token| token.into_owned()).collect()
}

fn hash(pointer: &JsonPointer) -> u64 {
    BuildHasherDefault::<DefaultHasher>::default().hash_one(pointer)
}

#[test]
fn the_pointer_of_no_token() {
    let empty = JsonPointer::default();
    assert_eq!(empty.as_str(), "");
    assert_eq!(empty.to_string(), "");
    assert_eq!(empty.to_fragment(), "");
    assert_eq!(tokens(&empty), Vec::<String>::new());
    assert_eq!(empty, read(""));
    assert_eq!(empty, JsonPointerFormat::FRAGMENT.read("").unwrap());
    assert_eq!(empty, JsonPointer::from_tokens(Vec::<String>::new()));
    assert_eq!(empty, "".parse().unwrap());
    // It has no parent, which is no pointer of one token without a token.
    assert_eq!(empty.parent(), None);
    // The pointer of one empty token is another.
    let one = read("/");
    assert_ne!(one, empty);
    assert_eq!(tokens(&one), [""]);
    assert_eq!(one.parent(), Some(empty));
}

#[test]
fn the_parent_drops_the_last_token_and_the_child_adds_one() {
    let table = [
        ("/a/b", "/a", "b"),
        ("/a", "", "a"),
        ("/", "", ""),
        ("//", "/", ""),
        ("/a//", "/a/", ""),
        ("/a~1b/c~0d", "/a~1b", "c~d"),
        ("/\u{e9}/\u{1F600}", "/\u{e9}", "\u{1F600}"),
        ("/a/b~1c", "/a", "b/c"),
    ];
    for (text, parent, last) in table {
        let pointer = read(text);
        let up = pointer.parent().expect(text);
        assert_eq!(up.as_str(), parent, "{text}");
        assert_eq!(up.child(last), pointer, "{text}");
        assert_eq!(tokens(&pointer).last().map(String::as_str), Some(last));
    }
}

#[test]
fn a_pointer_is_made_of_tokens() {
    let table: [(&[&str], &str); 8] = [
        (&[], ""),
        (&[""], "/"),
        (&["", ""], "//"),
        (&["a", "b"], "/a/b"),
        (&["a/b"], "/a~1b"),
        (&["~"], "/~0"),
        (&["~1"], "/~01"),
        (&["~/", "%", "\u{e9}"], "/~0~1/%/\u{e9}"),
    ];
    for (list, text) in table {
        let pointer = JsonPointer::from_tokens(list);
        assert_eq!(pointer.as_str(), text);
        assert_eq!(tokens(&pointer), list);
        assert_eq!(read(text), pointer);
    }
    // Any iterable of anything that gives a `str`: owned, borrowed and decoded.
    let owned = vec![String::from("a"), String::from("b/c")];
    assert_eq!(JsonPointer::from_tokens(&owned), read("/a/b~1c"));
    assert_eq!(JsonPointer::from_tokens(owned), read("/a/b~1c"));
    let pointer = read("/a~0/b");
    assert_eq!(JsonPointer::from_tokens(pointer.tokens()), pointer);
}

/// The pointers that are equal have one hash, and two that differ are not equal, among those of one
/// length.
#[test]
fn equal_pointers_have_one_hash_and_the_others_are_apart() {
    let ones = [
        read("/a~1b"),
        JsonPointerFormat::FRAGMENT.read("/a~1b").unwrap(),
        JsonPointerFormat::FRAGMENT.read("/a%7E1b").unwrap(),
        JsonPointer::from_tokens(["a/b"]),
        JsonPointer::default().child("a/b"),
        read("/a~1b").clone(),
    ];
    for one in &ones {
        assert_eq!(one, &ones[0]);
        assert_eq!(hash(one), hash(&ones[0]));
    }
    assert_eq!(ones.iter().cloned().collect::<HashSet<_>>().len(), 1);
    // Four texts of one length, and as many tokens one way or another.
    let apart = [
        read("/a/b"),
        read("/ab/"),
        read("/a~1b"),
        read("//ab"),
        read("/a~0b"),
        read("/aab"),
    ];
    for (at, one) in apart.iter().enumerate() {
        for other in &apart[at + 1..] {
            assert_ne!(one, other, "{one} {other}");
        }
    }
    assert_eq!(
        apart.iter().cloned().collect::<HashSet<_>>().len(),
        apart.len()
    );
}

/// The list that a caller gives and the one that he is given change no pointer.
#[test]
fn no_list_a_caller_holds_changes_a_pointer() {
    let mut given = vec![String::from("a"), String::from("b")];
    let pointer = JsonPointer::from_tokens(&given);
    given[0].push('x');
    given.push(String::from("c"));
    assert_eq!(pointer.as_str(), "/a/b");
    let mut got = tokens(&pointer);
    got[0].push('y');
    got.clear();
    assert_eq!(pointer.as_str(), "/a/b");
    assert_eq!(tokens(&pointer), ["a", "b"]);
    // A child and a parent are new pointers.
    let child = pointer.child("c");
    let parent = pointer.parent().unwrap();
    assert_eq!(
        (pointer.as_str(), child.as_str(), parent.as_str()),
        ("/a/b", "/a/b/c", "/a")
    );
}

/// The text, the fragment and the tokens of a token that is each ASCII character.
#[test]
fn each_ascii_character_as_a_token() {
    let plain = "ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789-._~!$&'()*+,;=:@/?";
    for byte in 0..=127u8 {
        let c = char::from(byte);
        let pointer = JsonPointer::from_tokens([c.to_string()]);
        let text = match c {
            '~' => "/~0".to_owned(),
            '/' => "/~1".to_owned(),
            other => format!("/{other}"),
        };
        assert_eq!(pointer.as_str(), text);
        let fragment = if plain.contains(c) {
            text.clone()
        } else {
            format!("/%{byte:02X}")
        };
        // The tilde and the slash are plain in a fragment, and are escaped as in a pointer.
        assert_eq!(pointer.to_fragment(), fragment, "{byte}");
        assert_eq!(
            JsonPointerFormat::FRAGMENT.read(&fragment).unwrap(),
            pointer
        );
        assert_eq!(JsonPointerFormat::STANDARD.read(&text).unwrap(), pointer);
        assert_eq!(tokens(&pointer), [c.to_string()]);
    }
}

#[test]
fn a_fragment_is_written_with_the_fewest_encodings_and_read_with_any() {
    let pointer =
        JsonPointer::from_tokens(["c%d", "e^f", "\u{e9}", "\u{20ac}", "\u{1F600}", " ", ""]);
    let fragment = "/c%25d/e%5Ef/%C3%A9/%E2%82%AC/%F0%9F%98%80/%20/";
    assert_eq!(pointer.to_fragment(), fragment);
    assert_eq!(JsonPointerFormat::FRAGMENT.read(fragment).unwrap(), pointer);
    // Every spelling that encodes more, in either case of the digits, is the same pointer.
    for spelling in [
        "%2Fc%25d/e%5ef/%c3%a9/%e2%82%ac/%f0%9f%98%80/%20/",
        "/%63%25%64/%65%5E%66/%C3%A9/%E2%82%AC/%F0%9F%98%80/%20/",
        "%2f%63%25%64%2f%65%5e%66%2f%c3%a9%2f%e2%82%ac%2f%f0%9f%98%80%2f%20%2f",
    ] {
        assert_eq!(
            JsonPointerFormat::FRAGMENT.read(spelling).unwrap(),
            pointer,
            "{spelling}"
        );
    }
    // A tilde that is written as `%7E` is an escape, and `~%30` is one.
    assert_eq!(
        tokens(&JsonPointerFormat::FRAGMENT.read("/%7E0%7E1/~%31").unwrap()),
        ["~/", "/"]
    );
}

/// A pointer pads to a width and is cut to a precision, as the `String` that it holds is.
#[test]
fn a_pointer_pads_as_a_string_does() {
    let pointer = read("/ab");
    assert_eq!(format!("[{pointer:>8}]"), "[     /ab]");
    assert_eq!(format!("[{pointer:<6}]"), "[/ab   ]");
    assert_eq!(format!("[{pointer:^7}]"), "[  /ab  ]");
    assert_eq!(format!("[{pointer:*>6}]"), "[***/ab]");
    assert_eq!(format!("[{pointer:.2}]"), "[/a]");
    assert_eq!(format!("[{pointer:6.2}]"), "[/a    ]");
    assert_eq!(format!("[{pointer:2}]"), "[/ab]");
    assert_eq!(format!("[{}]", JsonPointer::default()), "[]");
    assert_eq!(format!("[{:3}]", JsonPointer::default()), "[   ]");
    // The same as the string that it holds.
    assert_eq!(
        format!("{pointer:^9.2}"),
        format!("{:^9.2}", pointer.as_str())
    );
}

/// A pointer written is a text of the pointer's own UTF-8 octets.
#[test]
fn the_text_is_utf8_and_displays_as_itself() {
    let pointer = read("/\u{e9}/\u{1F600}");
    assert_eq!(pointer.as_str().as_bytes(), b"/\xC3\xA9/\xF0\x9F\x98\x80");
    assert_eq!(pointer.to_string(), pointer.as_str());
    assert_eq!(format!("{pointer:>20}").trim_start(), pointer.as_str());
    assert_eq!(
        format!("{pointer:?}"),
        "JsonPointer { text: \"/\u{e9}/\u{1F600}\" }"
    );
}
