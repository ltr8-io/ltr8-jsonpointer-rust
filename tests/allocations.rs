//! What a read allocates, counted by an allocator of the test's own: `is_valid` none, and `read`
//! one, of the size of the pointer's text. The count is of the calling thread, so no other test
//! of the process is in it.

#![allow(unsafe_code)]

use std::alloc::{GlobalAlloc, Layout, System};
use std::cell::Cell;

use ltr8_jsonpointer::JsonPointerFormat;

thread_local! {
    /// The allocations, reallocations and bytes asked for, of this thread.
    static COUNT: Cell<(usize, usize, usize)> = const { Cell::new((0, 0, 0)) };
}

struct Counting;

fn add(allocations: usize, reallocations: usize, bytes: usize) {
    // A thread that is being torn down has no count, and is not one of the test's.
    let _ = COUNT.try_with(|count| {
        let (a, r, b) = count.get();
        count.set((a + allocations, r + reallocations, b + bytes));
    });
}

// SAFETY: every call is the system allocator's, and the count is of a `Cell` of the thread.
unsafe impl GlobalAlloc for Counting {
    unsafe fn alloc(&self, layout: Layout) -> *mut u8 {
        add(1, 0, layout.size());
        unsafe { System.alloc(layout) }
    }
    unsafe fn dealloc(&self, ptr: *mut u8, layout: Layout) {
        unsafe { System.dealloc(ptr, layout) }
    }
    unsafe fn realloc(&self, ptr: *mut u8, layout: Layout, new_size: usize) -> *mut u8 {
        add(0, 1, new_size);
        unsafe { System.realloc(ptr, layout, new_size) }
    }
    unsafe fn alloc_zeroed(&self, layout: Layout) -> *mut u8 {
        add(1, 0, layout.size());
        unsafe { System.alloc_zeroed(layout) }
    }
}

#[global_allocator]
static ALLOCATOR: Counting = Counting;

/// The allocations, reallocations and bytes of a call.
fn counted<T>(call: impl FnOnce() -> T) -> (T, (usize, usize, usize)) {
    COUNT.with(|count| count.set((0, 0, 0)));
    let answer = call();
    (answer, COUNT.with(Cell::get))
}

#[test]
fn a_read_allocates_once_of_the_size_of_the_text_and_a_check_never() {
    let many = "/ab".repeat(171);
    let escaped = "/~0~1".repeat(100);
    let one = format!("/{}", "x".repeat(512));
    let accents = format!("/{}", "\u{e9}".repeat(200));
    let pointers = [
        many,
        escaped,
        one,
        accents,
        String::from("/"),
        String::from("/a"),
    ];
    for text in &pointers {
        let (answer, count) = counted(|| JsonPointerFormat::STANDARD.read(text));
        let pointer = answer.unwrap();
        // One allocation, which is the text's size exactly: no reallocation, and no spare.
        assert_eq!(count, (1, 0, text.len()), "{}", text.len());
        assert_eq!(pointer.as_str(), text);
        let ((), count) = counted(|| assert!(JsonPointerFormat::STANDARD.is_valid(text)));
        assert_eq!(count, (0, 0, 0));
        let format = JsonPointerFormat::builder()
            .max_length(8192)
            .build()
            .unwrap();
        let ((), count) = counted(|| assert!(format.is_valid(text)));
        assert_eq!(count, (0, 0, 0));
    }
    // An empty pointer allocates nothing, and a text that is refused allocates nothing.
    let (_, count) = counted(|| JsonPointerFormat::STANDARD.read(""));
    assert_eq!(count, (0, 0, 0));
    let (answer, count) = counted(|| JsonPointerFormat::STANDARD.read("/a~"));
    assert!(answer.is_err());
    assert_eq!(count, (0, 0, 0));
}

#[test]
fn a_fragment_allocates_once_of_the_size_of_the_octets() {
    let fragments = [
        ("/a%2Fb/%C3%A9", 7),
        ("/%41%42%43", 4),
        ("/ab/cd", 6),
        ("%2F", 1),
    ];
    for (text, octets) in fragments {
        let (answer, count) = counted(|| JsonPointerFormat::FRAGMENT.read(text));
        let pointer = answer.unwrap();
        assert_eq!(pointer.as_str().len(), octets, "{text}");
        assert_eq!(count, (1, 0, octets), "{text}");
        let ((), count) = counted(|| assert!(JsonPointerFormat::FRAGMENT.is_valid(text)));
        assert_eq!(count, (0, 0, 0), "{text}");
    }
    let long = "/%C3%A9".repeat(1000);
    let (answer, count) = counted(|| JsonPointerFormat::FRAGMENT.read(&long));
    assert_eq!(answer.unwrap().as_str().len(), 3000);
    assert_eq!(count, (1, 0, 3000));
}

/// The read of the text as given, every quiet form that refuses, every refusal, and every check
/// allocate nothing; a refused read of a length counts the text and allocates nothing.
#[test]
fn the_text_as_given_a_refusal_and_a_check_allocate_nothing() {
    let short = JsonPointerFormat::builder().max_length(3).build().unwrap();
    let pointer = JsonPointerFormat::STANDARD.read("/a~1b").unwrap();
    let (_, count) = counted(|| {
        assert!(JsonPointerFormat::STANDARD.read_str("/a~1b").is_ok());
        assert!(JsonPointerFormat::FRAGMENT.try_read_str("/a%41").is_some());
        assert!(JsonPointerFormat::STANDARD.try_read("/a~").is_none());
        assert!(short.read("/abcd").is_err());
        assert!(short.try_read_value("/abcd", 0, |n, _| n + 1).is_none());
        assert!(JsonPointerFormat::STANDARD.is_writable(&pointer));
        assert!(!short.is_writable(&pointer));
        assert!(JsonPointerFormat::FRAGMENT.is_writable_parts(&["\u{e9}", "a"]));
        assert!(short.write(&mut String::new(), &pointer).is_err());
    });
    assert_eq!(count, (0, 0, 0));
}

/// A write allocates only what the sink grows by, and nothing where the sink has room.
#[test]
fn a_write_allocates_only_what_the_sink_grows_by() {
    let pointer = JsonPointerFormat::STANDARD.read("/a~1b/\u{e9}").unwrap();
    let mut text = String::with_capacity(64);
    let mut octets: Vec<u8> = Vec::with_capacity(64);
    let (_, count) = counted(|| {
        JsonPointerFormat::STANDARD
            .write(&mut text, &pointer)
            .unwrap();
        JsonPointerFormat::FRAGMENT
            .write(&mut octets, &pointer)
            .unwrap();
        JsonPointerFormat::FRAGMENT
            .write_parts(&mut text, &["c d"])
            .unwrap();
        JsonPointerFormat::STANDARD
            .write_str(&mut octets, "/x")
            .unwrap();
    });
    assert_eq!(count, (0, 0, 0));
    assert_eq!(text, "/a~1b/\u{e9}/c%20d");
    assert_eq!(octets, b"/a~1b/%C3%A9/x");
}

/// A fold allocates nothing for tokens of no escape, and one buffer for those of one, which in a
/// fragment is a `~` or a `%`: no text of the whole pointer is made.
#[test]
fn a_fold_allocates_one_buffer_for_tokens_that_hold_an_escape() {
    let fold = |format: JsonPointerFormat, text: &str| {
        counted(|| format.read_value(text, 0, |n, _| n + 1))
    };
    let (standard, fragment) = (JsonPointerFormat::STANDARD, JsonPointerFormat::FRAGMENT);
    assert_eq!(fold(standard, "/a/bc/d"), (Ok(3), (0, 0, 0)));
    assert_eq!(fold(fragment, "/a/bc/d"), (Ok(3), (0, 0, 0)));
    // A separator written `%2F` is no escape of a token.
    assert_eq!(fold(fragment, "%2Fa%2f%2Fbc"), (Ok(3), (0, 0, 0)));
    // The buffer is made once, as large as the first token that holds an escape, and grows only
    // for a later one that is longer as written: at most once a token, never within one.
    let long = |unit: &str, count| format!("/{}", unit.repeat(count));
    let wide = JsonPointerFormat::builder()
        .max_length(8192)
        .build()
        .unwrap();
    let wide_fragment = JsonPointerFormat::builder()
        .form(ltr8_jsonpointer::Form::Fragment)
        .max_length(65536)
        .build()
        .unwrap();
    for (format, text, tokens, growths) in [
        (standard, "/a~0/b~1".to_owned(), 2, 0),
        (fragment, "/a~0/b~1".to_owned(), 2, 0),
        (fragment, "/%41/%C3%A9/c".to_owned(), 3, 0),
        (fragment, "/%7E0%7e1/a".to_owned(), 2, 0),
        (fragment, "/%41".repeat(2000), 2000, 0),
        (wide_fragment, long("%41", 20_000), 1, 0),
        (wide_fragment, long("%C3%A9", 10_000), 1, 0),
        (wide, long("~0", 4_000), 1, 0),
        (wide_fragment, long("~1", 20_000), 1, 0),
        (wide_fragment, format!("/%41{}", long("%41", 20_000)), 2, 1),
        (wide, format!("/~0{}", long("~1", 4_000)), 2, 1),
    ] {
        let (answer, (allocations, reallocations, _)) = fold(format, &text);
        assert_eq!(
            (answer, allocations, reallocations),
            (Ok(tokens), 1, growths),
            "{}",
            &text[..text.len().min(20)]
        );
    }
}

/// A check answers true exactly where its write or its read succeeds, and allocates nothing, over
/// generated tokens and texts under formats of several bounds, and of a pointer far past its bound.
#[test]
fn a_check_answers_as_its_write_and_read_and_allocates_nothing() {
    let pool = [
        "",
        "a",
        "~",
        "/",
        "%",
        "%41",
        " ",
        "\u{e9}",
        "\u{1F600}",
        "~2",
    ];
    let formats = [
        JsonPointerFormat::STANDARD,
        JsonPointerFormat::FRAGMENT,
        JsonPointerFormat::builder()
            .min_length(3)
            .max_length(7)
            .build()
            .unwrap(),
        JsonPointerFormat::builder()
            .form(ltr8_jsonpointer::Form::Fragment)
            .min_length(4)
            .max_length(13)
            .build()
            .unwrap(),
    ];
    let mut seed: u64 = 0x0043_4845_434B;
    let mut next = |end: usize| {
        seed = seed.wrapping_mul(6_364_136_223_846_793_005).wrapping_add(1);
        (seed >> 33) as usize % end
    };
    for _ in 0..4_000 {
        let tokens: Vec<String> = (0..next(4))
            .map(|_| (0..next(4)).map(|_| pool[next(pool.len())]).collect())
            .collect();
        let pointer = ltr8_jsonpointer::JsonPointer::from_tokens(&tokens);
        let text: String = (0..next(6)).map(|_| pool[next(pool.len())]).collect();
        for format in formats {
            let (checks, count) = counted(|| {
                [
                    format.is_writable(&pointer),
                    format.is_writable_parts(&tokens),
                    format.is_writable_str(&text),
                    format.is_valid(&text),
                    format.is_valid(text.as_bytes()),
                ]
            });
            assert_eq!(count, (0, 0, 0));
            let wrote = [
                format.write(&mut String::new(), &pointer).is_ok(),
                format.write_parts(&mut Vec::new(), &tokens).is_ok(),
                format.write_str(&mut String::new(), &text).is_ok(),
                format.read(&text).is_ok(),
                format.read(text.as_bytes()).is_ok(),
            ];
            assert_eq!(checks, wrote, "{format:?} {tokens:?} {text:?}");
        }
    }
    let far = ltr8_jsonpointer::JsonPointer::from_tokens(["\u{1F600}".repeat(100_000)]);
    let (checks, count) = counted(|| {
        [
            JsonPointerFormat::STANDARD.is_writable(&far),
            JsonPointerFormat::FRAGMENT.is_writable(&far),
            JsonPointerFormat::FRAGMENT.is_writable_parts(&[far.as_str()]),
        ]
    });
    assert_eq!((checks, count), ([false; 3], (0, 0, 0)));
}
