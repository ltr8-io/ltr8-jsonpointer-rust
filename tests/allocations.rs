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

/// A fold allocates nothing for tokens of no escape, and one buffer for those of one.
#[test]
fn a_fold_allocates_one_buffer_for_tokens_that_hold_an_escape() {
    let (answer, count) =
        counted(|| JsonPointerFormat::STANDARD.read_value("/a/bc/d", 0, |n, _| n + 1));
    assert_eq!((answer, count), (Ok(3), (0, 0, 0)));
    let (answer, count) =
        counted(|| JsonPointerFormat::STANDARD.read_value("/a~0/b~1", 0, |n, _| n + 1));
    assert_eq!(answer, Ok(2));
    assert_eq!(count.0, 1, "{count:?}");
}
