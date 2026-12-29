//! Measures reads, writes and walks at a size: `measure <what> <octets>`, where `what` is one of
//! the names below. Run it in release mode, under `/usr/bin/time -l` on macOS or `-v` on Linux for
//! the peak memory. Each text is of `octets` bytes, which the format is given as its limit, so
//! 8,192 and 65,536 are the greatest lengths of a pointer and of a fragment.
//!
//! - `pointer-many`, `pointer-one`, `pointer-escapes`, `fragment-many`, `fragment-one`,
//!   `fragment-encoded`: the text, read. Many is tokens of one character, one is a token of the
//!   whole text, escapes is `~0` and `~1` over and over, encoded is a fragment of `%` and two
//!   digits throughout.
//! - `valid-pointer-many`, `valid-fragment-encoded`: the same, asked whether and nothing more.
//! - `fault-start`, `fault-end`: a pointer of many tokens with a fault at its first byte, which is
//!   not a `/`, or at its last, a `~`; `fault-encoding`: the last byte is an octet of no UTF-8.
//! - `tokens`, `tokens-one`, `tokens-escaped`: the tokens of a pointer of many, of one, and of many
//!   with escapes, all of them walked.
//! - `from-tokens`, `to-fragment`, `parent`, `child`: a pointer made,
//!   written, shortened, lengthened.
//! - `size-zero`: `octets` bytes of zero, more than the default limit of a pointer, refused by the
//!   quiet read for their size alone. They are never touched.
//! - `writable-far`, `writable-fragment-far`: a pointer of one token of `octets` bytes, asked by
//!   the format of no option whether it is written, which counts no further than past its bound.

use std::env;
use std::hint::black_box;
use std::time::Instant;

use ltr8_jsonpointer::{Form, JsonPointer, JsonPointerFormat};

fn main() {
    let args: Vec<String> = env::args().collect();
    let [_, what, octets] = &args[..] else {
        panic!("measure <what> <octets>");
    };
    let octets: usize = octets.parse().expect("a number");
    let builder = if what.contains("fragment") {
        JsonPointerFormat::builder().form(Form::Fragment)
    } else {
        JsonPointerFormat::builder()
    };
    // A refusal for size is asked of the default limit and a text of any size.
    let format = if what == "size-zero" || what.starts_with("writable") {
        builder.build()
    } else {
        builder.max_length(octets as u64).build()
    }
    .expect("a format");
    let many = |unit: &str| unit.repeat(octets / unit.len());
    let one = || format!("/{}", "a".repeat(octets - 1));
    let (answer, nanos, size) = match what.as_str() {
        "pointer-many" | "valid-pointer-many" => {
            let text = many("/a");
            if what.starts_with("valid") {
                run(
                    text.len(),
                    20,
                    || format.is_valid(&text),
                    |a| format!("{a}"),
                )
            } else {
                run(text.len(), 20, || format.read(&text), shown)
            }
        }
        "pointer-one" | "fragment-one" => {
            let one = one();
            run(one.len(), 20, || format.read(&one), shown)
        }
        "pointer-escapes" => {
            let text = many("/~0~1");
            run(text.len(), 20, || format.read(&text), shown)
        }
        "fragment-many" => {
            let text = many("/a");
            run(text.len(), 20, || format.read(&text), shown)
        }
        "fragment-encoded" | "valid-fragment-encoded" => {
            let text = many("/%C3%A9%41");
            if what.starts_with("valid") {
                run(
                    text.len(),
                    20,
                    || format.is_valid(&text),
                    |a| format!("{a}"),
                )
            } else {
                run(text.len(), 20, || format.read(&text), shown)
            }
        }
        "fault-start" | "fault-end" | "fault-encoding" => {
            let mut text = many("/a").into_bytes();
            let last = text.len() - 1;
            match what.as_str() {
                "fault-start" => text[0] = b'x',
                "fault-end" => text[last] = b'~',
                _ => text[last] = 0xFF,
            }
            run(
                text.len(),
                20,
                || format.try_read(&text),
                |a| format!("{a:?}"),
            )
        }
        "tokens" | "tokens-one" | "tokens-escaped" => {
            let text = match what.as_str() {
                "tokens" => many("/a"),
                "tokens-one" => one(),
                _ => many("/~0~1"),
            };
            let pointer = format.read(&text).expect("a pointer");
            run(
                text.len(),
                20,
                || pointer.tokens().map(|t| t.len()).sum::<usize>(),
                |a| format!("{a} bytes of tokens"),
            )
        }
        "from-tokens" => {
            let tokens: Vec<&str> = vec!["a"; octets / 2];
            run(
                octets,
                20,
                || JsonPointer::from_tokens(&tokens),
                shown_pointer,
            )
        }
        "to-fragment" => {
            let pointer = JsonPointer::from_tokens(vec!["\u{e9}a"; octets / 4]);
            run(
                pointer.as_str().len(),
                20,
                || pointer.to_fragment(),
                |a| format!("{} bytes", a.len()),
            )
        }
        "parent" | "child" => {
            let pointer = format.read(&many("/a")).expect("a pointer");
            if what == "parent" {
                run(
                    octets,
                    20,
                    || pointer.parent(),
                    |a| format!("{} bytes", a.as_ref().map_or(0, |p| p.as_str().len())),
                )
            } else {
                run(octets, 20, || pointer.child("b"), shown_pointer)
            }
        }
        "writable-far" | "writable-fragment-far" => {
            let plain = if what.contains("fragment") {
                JsonPointerFormat::FRAGMENT
            } else {
                JsonPointerFormat::STANDARD
            };
            let pointer = JsonPointer::from_tokens(["a".repeat(octets - 1)]);
            run(
                octets,
                2_000,
                || plain.is_writable(&pointer),
                |a| format!("{a}"),
            )
        }
        "size-zero" => {
            let text = vec![0u8; octets];
            run(
                text.len(),
                2_000_000,
                || format.try_read(&text),
                |a| format!("{a:?}"),
            )
        }
        other => panic!("{other} is no measure"),
    };
    println!(
        "{what} {octets} octets, a text of {size} bytes: {answer}, {nanos:.1} ns, {:.3} ns a byte",
        nanos / size as f64
    );
}

fn shown<E: std::fmt::Debug>(answer: &Result<JsonPointer, E>) -> String {
    match answer {
        Ok(pointer) => format!("{} bytes read", pointer.as_str().len()),
        Err(error) => format!("{error:?}"),
    }
}

fn shown_pointer(pointer: &JsonPointer) -> String {
    format!("{} bytes", pointer.as_str().len())
}

/// The time of one call, the best of five runs of `turns` calls each. The answer is shown after
/// the clock has stopped, and is of the last call.
fn run<T>(
    size: usize,
    turns: u32,
    mut call: impl FnMut() -> T,
    show: impl Fn(&T) -> String,
) -> (String, f64, usize) {
    let mut best = f64::MAX;
    let mut last = None;
    for _ in 0..5 {
        // The last answer of the run before is dropped before this one starts, so that only one
        // answer is held when the memory is read.
        last = None;
        let start = Instant::now();
        for turn in 0..turns {
            let answer = black_box(call());
            if turn + 1 == turns {
                last = Some(answer);
            }
        }
        best = best.min(start.elapsed().as_nanos() as f64 / f64::from(turns));
    }
    (show(&last.expect("a call")), best, size)
}
