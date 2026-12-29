# ltr8-jsonpointer

`ltr8-jsonpointer` is a Rust library that reads and writes JSON Pointers,
[RFC 6901](https://www.rfc-editor.org/rfc/rfc6901), as text and as URI fragment identifiers. It
reads a text strictly and refuses it with a reason and a place. It has one dependency,
ltr8-unicode-units, needs no standard library but does need `alloc`, and uses no `unsafe`.

A JSON Pointer is a string that names one value of a JSON document: reference tokens each after a
`/`, in which `~0` stands for `~` and `~1` for `/`. `/foo/0` is the first element of the array that
is the member `foo`, and the empty string is the whole document. The library evaluates no pointer
against a document: section 4's evaluation and section 7's error handling are an application's.

It is the Rust port of the ltr8-jsonpointer project, one library in several languages, whose hub is
[ltr8-io/ltr8-jsonpointer](https://github.com/ltr8-io/ltr8-jsonpointer). The documentation of the
ltr8 libraries is published at https://ltr8.io.

## Install

```sh
cargo add ltr8-jsonpointer
```

Or in `Cargo.toml`:

```toml
[dependencies]
ltr8-jsonpointer = "1.0"
```

## Use

```rust
use ltr8_jsonpointer::{
    Constraint, Form, JsonPointer, JsonPointerFormat, JsonPointerParserError, Reason, array_index,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // A format reads a pointer. The pointer holds its text, and its tokens are decoded when they
    // are asked for.
    let pointer = JsonPointerFormat::STANDARD.read("/foo/a~1b/0")?;
    assert_eq!(pointer.tokens().collect::<Vec<_>>(), ["foo", "a/b", "0"]);
    assert_eq!(pointer.as_str(), "/foo/a~1b/0");
    assert_eq!(array_index("0"), Some(0));

    // The same format writes one, into a `String` or a `Vec<u8>`; the fragment's has no `#`.
    let made = JsonPointer::from_tokens(["c%d", "e^f", "\u{e9}"]);
    let mut fragment = String::new();
    JsonPointerFormat::FRAGMENT.write(&mut fragment, &made)?;
    assert_eq!(fragment, "/c%25d/e%5Ef/%C3%A9");
    assert_eq!(JsonPointerFormat::FRAGMENT.read(&fragment)?, made);

    // A text refused says why, and where in bytes.
    assert!(matches!(
        JsonPointerFormat::STANDARD.read("/a~2"),
        Err(JsonPointerParserError::Syntax { reason: Reason::Escape, index: 2, .. })
    ));

    // A format with a bound: 16 code points at most, in a `static` if the program likes.
    static SHORT: JsonPointerFormat = match JsonPointerFormat::builder().max_length(16).build() {
        Ok(format) => format,
        Err(_) => panic!("no such format"),
    };
    assert!(SHORT.is_valid("/a/b"));
    assert!(matches!(
        SHORT.read("/a/b/c/d/e/f/g/h/i"),
        Err(JsonPointerParserError::Length {
            constraint: Constraint::MaxLength,
            count: 18,
            bound: 16,
            ..
        })
    ));
    assert_eq!(SHORT.form(), Form::Text);
    Ok(())
}
```

The pointer is a type of the library's own, since Rust has none: a struct that holds the text. One
text stands for one pointer, so two pointers are equal where their texts are, and the empty text is
the pointer of no token. Its field is private, so no pointer is made of a text that is no pointer.

## The format

A `JsonPointerFormat` is one immutable value that reads a text of its form and writes a pointer as
one, under the same options. `JsonPointerFormat::STANDARD` is a pointer's text and
`JsonPointerFormat::FRAGMENT` a URI fragment identifier, each of no other option;
`JsonPointerFormat::builder()` makes another, with `form`, `min_length` and `max_length`, and
`build()` refuses options that admit nothing with a `BuildError`. A format is `Copy`, `Send` and
`Sync`, holds nothing of what it read, and is built in a `const`. Its accessors, `form()`,
`min_length()` and `max_length()`, answer the options in force, the defaults included, so a format
built again from them is equal to the first.

| Method | Answers |
|---|---|
| `read(text)` | the pointer, a `Result<JsonPointer, JsonPointerParserError>` |
| `read_str(text)` | the text as given, borrowed: a `Result<&str, _>`, judged as `read` judges it |
| `read_value(text, start, fold)` | the caller's fold over the tokens, decoded, from `start`, with no pointer made |
| `try_read`, `try_read_str`, `try_read_value` | the same, or `None` where the read refuses: no error is made |
| `is_valid(text)` | whether `read` reads it; it allocates nothing |
| `write(sink, &pointer)` | appends the pointer in the form to a `String` or a `Vec<u8>` |
| `write_parts(sink, &tokens)` | appends the pointer of these tokens, each escaped |
| `write_str(sink, text)` | appends the text as given, where `read_str` reads it |
| `is_writable(&pointer)`, `is_writable_parts(&tokens)`, `is_writable_str(text)` | whether the write writes it; it spells nothing |

A text is anything that gives its bytes, borrowed: a `str`, a `String`, a slice of either, or octets
that may be no UTF-8, which are refused as `Encoding` where they are not. A range of a larger text
is read from a slice of it, and nothing is copied. An index counts bytes from the start of what is
given, and stands before a character. The same UTF-8 gives the same answer as a `str` and as octets.

Every read of one format reads the same texts, and refuses each with the same error. The fold is
called once a token, in order, only after the whole text is judged, and never for a text refused.
A token with no escape is borrowed from the text, and one with an escape, in a fragment a `~` or a
`%`, is decoded into one buffer the read reuses, which grows at most once a token.

**What a write writes.** A pointer's text is its one text. A fragment is written with the fewest
percent-encodings: each octet of the text's UTF-8 that the grammar admits is itself, and every other
is `%` and two upper-case digits. The format's read of what it writes answers an equal pointer: one
of the same text, which is the same tokens. A write is held to the format's bounds, by the length
of the text it would append, so `STANDARD` refuses to write a pointer of more than 1,024 code
points. That is the one place the read and the write part: a bound judges the text's spelling, and
a fragment read under a `min_length` may be written shorter, as `/%41%41`, seven code points, is
written `/AA`, three. `read_str` and `write_str` go both ways under every option. A refused write
appends nothing. A token is a `str`, which holds no lone surrogate, so no write meets a token it
cannot spell. `as_str()`, `to_fragment()` and `Display` are held to no bound.

**A caller's own error.** Every read and write answers the library's `JsonPointerParserError`, which
holds nothing of the input. A caller that wants its own makes it at the call, where it holds the
text, the slice and the format, with `map_err` or a `From` of its own; the function is called for a
refusal alone, never by a quiet read or a check:

```rust
use ltr8_jsonpointer::{JsonPointer, JsonPointerFormat, JsonPointerParserError};

#[derive(Debug)]
struct FieldError {
    text: String,
    error: JsonPointerParserError,
}

fn field(text: &str) -> Result<JsonPointer, FieldError> {
    JsonPointerFormat::STANDARD
        .read(text)
        .map_err(|error| FieldError { text: text.to_owned(), error })
}

assert_eq!(field("a").unwrap_err().text, "a");
```

## The public surface

| Name | What it does |
|---|---|
| `JsonPointerFormat` | The format: `STANDARD`, `FRAGMENT`, `builder()`, and the reads and writes above |
| `JsonPointerFormatBuilder` | `form(Form)`, `min_length(n)`, `max_length(n)`, each a `u64`, then `build()`, a `Result` |
| `Form` | `Text`, the default, or `Fragment` |
| `Sink` | What a write appends to: `String` and `Vec<u8>`, and no other, the trait sealed |
| `JsonPointer` | A pointer. `Clone`, `Eq`, `Hash`, `Default` (the pointer of no token), `Display`, `FromStr` (the read of `STANDARD`) |
| `JsonPointer::from_tokens(tokens)` | A pointer of tokens, which refuses nothing |
| `pointer.tokens()` | The tokens decoded, an iterator of `Cow<str>`, borrowed where a token has no escape |
| `pointer.parent()` | The pointer without its last token, an `Option`: `None` for the pointer of no token |
| `pointer.child(token)` | The pointer with one more token, which refuses nothing |
| `pointer.as_str()`, `to_string()` | The text. Its UTF-8 octets are `as_str().as_bytes()` |
| `pointer.to_fragment()` | The fragment, a `String`, with the fewest percent-encodings |
| `is_array_index(token)`, `array_index(token)`, `is_after_last(token)` | What section 4 says of a token |
| `JsonPointerParserError` | `Syntax { reason, index }` or `Length { constraint, count, bound }` |
| `Reason` | `Character`, `Percent`, `Encoding`, `Start`, `Escape` |
| `Constraint` | `MinLength`, `MaxLength`: which bound a `Length` broke |
| `BuildError` | Options that make no format, with a message that says why |

The enums are `#[non_exhaustive]`: a minor version may add a reason or a constraint, and a caller
that matches every one keeps a default arm.

## From 1.0

The parser and the value's reads are gone; each is a call on a format.

| 1.0 | Now |
|---|---|
| `JsonPointer::parse(text)` | `JsonPointerFormat::STANDARD.read(text)`; `FromStr` stays, and is that read |
| `JsonPointer::parse_fragment(text)` | `JsonPointerFormat::FRAGMENT.read(text)` |
| `JsonPointer::is_valid(text)`, `is_valid_fragment(text)` | `JsonPointerFormat::STANDARD.is_valid(text)`, `FRAGMENT.is_valid(text)` |
| `JsonPointerParser::builder()`, `fragment_builder()` | `JsonPointerFormat::builder()`, `.form(Form::Fragment)` |
| `JsonPointerParser`, `JsonPointerParserBuilder` | `JsonPointerFormat`, `JsonPointerFormatBuilder` |
| `parser.parse(text)`, `parser.is_valid(text)` | `format.read(text)`, `format.is_valid(text)` |
| `.min_length(n)`, `.max_length(n)` of a `usize` | the same of a `u64` |
| `JsonPointerParserError::Constraint { constraint, bound: Some(n) }` | `JsonPointerParserError::Length { constraint, count, bound: n }` |
| `.ok()` of a read | `try_read`, which makes no error |
| `pointer.as_str()`, `to_fragment()` | the same, held to no bound; `format.write` is held to the format's |

## What is read

A pointer's text is empty, or each token after a `/`. In a token `~0` is `~` and `~1` is `/`, read
from the left, so `~01` is the token `~1`. Every other character stands for itself, a control
character, a space, `%`, `#` and every character beyond ASCII among them.

A fragment is RFC 3986's `fragment`, written without the `#` that separates it from the rest of a
URI: what a URI parser hands back as the fragment. A `#` is refused like any other character the
grammar does not hold. The grammar holds the letters and digits of ASCII, ``-._~!$&'()*+,;=:@/?``,
and `%` followed by two hexadecimal digits of either case. The octets that the fragment stands for,
each `%XX` the octet it encodes, are a pointer's text in UTF-8, so any octet may be encoded: `%2F`
is a `/` and separates tokens, and `%7E0` is the escape `~0`. Writing gives each octet that the
grammar holds as itself and every other as `%` and two upper-case digits.

## What it refuses

A text is judged in these layers, and refused for the first fault of the lowest that has one. The
length is judged before them.

| Layer | `Reason` | What is wrong | `index` |
|---|---|---|---|
| 1, a fragment only | `Character` | a byte that the grammar does not hold | that byte |
| 1, a fragment only | `Percent` | a `%` without two hexadecimal digits, at the end too | the `%` |
| 2 | `Encoding` | octets that are not well-formed UTF-8, by Table 3-7 of the Unicode Standard | the first octet of the sequence that is not, which in a fragment is the `%` that writes it |
| 3 | `Start` | a pointer that is not empty and does not begin with `/` | 0 |
| 3 | `Escape` | a `~` without `0` or `1` after it, at the end too | the `~`, in a fragment the `%` of a `%7E` |

The reason and the index name the same place in every port of the project, and here the index counts
bytes, where another port's may count another unit. The message is this port's own and holds nothing
of the text, so a `JsonPointerParserError` is safe to log. A lone surrogate is no text: Rust's `str`
holds none, and octets that encode one are refused as `Encoding`.

The host's own functions answer near and not the same. `str::from_utf8` gives the index of an
`Encoding` rightly, and the library judges, through ltr8-unicode-units, to the same answer.
`u64::from_str` reads `+1` and `007` as numbers, which are no array index, so the library reads a
token itself.

## The limits

A read refuses a text longer than its `max_length`, which is 1,024 code points for a pointer
and 8,192 for a fragment where it is not set, and a format can raise that to 8,192 and 65,536 at
most. The bounds are the library's and no standard's, since RFC 6901 bounds no pointer and RFC 3986
no fragment. A text is counted as it is written, so `~0` counts two and in a fragment `%C3%A9`
counts six. A character is one code point however many octets it has, and each maximal subpart of
octets that are no UTF-8 is one (section 3.9 of the Unicode Standard); ltr8-unicode-units counts
them. A text longer than the upper bound is for a parser of one's own. A format's write is held
to its bounds by the text it would append; making a pointer of tokens, `as_str` and `to_fragment`
are not.

| Option | Admits | Where it is not set | Upper bound, pointer | Upper bound, fragment |
|---|---|---|---|---|
| `max_length` | a text of at most this length | 1,024, or 8,192 for a fragment | 8,192 | 65,536 |
| `min_length` | a text of at least this length | 0 | 8,192 | 65,536 |

```rust
use ltr8_jsonpointer::{Constraint, JsonPointerFormat, JsonPointerParserError};

fn main() -> Result<(), ltr8_jsonpointer::BuildError> {
    // A pointer of 4,096 code points at most, past the default of 1,024.
    let format = JsonPointerFormat::builder().max_length(4096).build()?;
    assert!(format.is_valid(&format!("/{}", "a".repeat(2000))));
    // A text past the bound is refused for its length, not as malformed, whatever else is wrong.
    let refusal = format.read(&"~".repeat(5000)).unwrap_err();
    assert!(matches!(
        refusal,
        JsonPointerParserError::Length {
            constraint: Constraint::MaxLength,
            count: 5000,
            bound: 4096,
            ..
        }
    ));
    Ok(())
}
```

The length is judged first, `min_length` before `max_length`, by ltr8-unicode-units, which reads
nothing of a text that its size in octets settles and no more of another than the answer needs. A
`JsonPointerParserError::Length` names the bound broken and has no index: its `bound` is the figure
the length was held to, and its `count` the length in code points, of the text read or of the text
a write would have appended. A read counts it only when it makes the error, which `try_read` and
`is_valid` never do. `JsonPointerParserError` is the one type of the two kinds; a later version may
add a kind, so a `match` on it keeps an arm for the rest. A malformed text is a
`JsonPointerParserError::Syntax`, and the two are told apart by the variant. The empty text is a
pointer, so a `max_length` of 0 admits it and nothing more.

Options make no format in two cases, and `build` says why in a `BuildError`: a `max_length` above
its upper bound, which is not allowed, and a `min_length` above the `max_length` set or by default,
which admits nothing. A setter called twice keeps the second. An option is a `u64`, so a number
below 0 cannot be given. Two formats are equal where their form and their bounds in force are.

## How much it costs

Measured with `examples/measure.rs`, a release build on one arm64 laptop that other work was
sharing, the best of five runs of 20 calls, at the greatest lengths the options admit. The times of
one run move by a tenth or more with the load.

| What | Text | Time | A byte |
|---|---|---:|---:|
| `read`, 4,096 tokens of one character | 8,192 octets | 2.8 us | 0.34 ns |
| `read`, one token | 8,192 octets | 2.8 us | 0.34 ns |
| `read`, `~0~1` throughout | 8,190 octets | 2.8 us | 0.34 ns |
| `is_valid`, 4,096 tokens | 8,192 octets | 2.5 us | 0.3 ns |
| `read` of `FRAGMENT`, 32,768 tokens | 65,536 octets | 220 us | 3.4 ns |
| `read` of `FRAGMENT`, one token | 65,536 octets | 176 us | 2.7 ns |
| `read` of `FRAGMENT`, `%C3%A9%41` throughout | 65,530 octets | 252 us | 3.8 ns |
| `is_valid` of `FRAGMENT`, the same | 65,530 octets | 193 us | 2.9 ns |
| a fault at the first byte, or the last | 8,192 octets | 0.18 to 2.5 us | 0.02 to 0.3 ns |
| `tokens`, one token, all walked | 8,192 octets | 0.7 us | 0.08 ns |
| `tokens`, 4,096 tokens, all walked | 8,192 octets | 18 us | 2.2 ns |
| `tokens`, `~0~1` throughout, all walked | 8,190 octets | 39 us | 4.7 ns |
| `from_tokens`, 4,096 tokens | 8,192 octets | 9.6 us | 1.2 ns |
| `to_fragment`, with a character of two octets in each token | 8,192 octets | 28 us | 3.4 ns |
| `parent`, `child` | 8,192 octets | 0.14 us, 0.27 us | |

Each cost is at most linear in the text, whatever its tokens: `tokens` of 8,192 octets takes 0.7 us
for one token and 18 us for 4,096. A fault is found after a pass for the encoding, since the
encoding is judged before the start and the escapes. The peak memory of each run, with the texts of
the run, was 1.7 to 2.1 MB, and 1.7 MB where a text of 1 GiB was refused. A text of more than four
times a bound in octets costs `is_valid` and `try_read` a comparison on its length, 3.0 to 3.2 ns
whatever its size, timed over two million calls of `try_read` on a text of 1 GiB of zero bytes that
is never touched, with the answer shown after the clock stops. `read` refuses it for the same
reason, and then counts its code points for the error's `count`, which reads every byte. A text
between the limit and four times it in octets is now counted in code points, which reads it as far
as the count needs, and not judged on its length alone. A test holds the answer for 1 GiB of them,
and a test holds no clock, so the cost is measured and not tested. `is_valid`, `read_str`, every
check and every refusal allocate nothing, `read` makes one `String` of the size of the pointer's
text, and a write allocates only what its sink grows by, which tests count. The empty pointer
allocates nothing.

A check of a write, `is_writable` or `is_writable_parts`, counts the text it would write no further
than the first character that takes it past `max_length`, so that what it reads is bounded by the
format and not by the value: of a pointer of one token, it took 3.1 us under `STANDARD` and 8.4 us
under `FRAGMENT` whether the pointer was of 8,192 octets, 1,000,000 or 100,000,000 (`writable-far`
and `writable-fragment-far`). A refused write counts the whole text again, for its error's `count`.

## Requirements

- Rust 1.85 or later, edition 2024.
- The library needs `alloc` and not the standard library, and builds for `thumbv7m-none-eabi`. Its
  one dependency, [ltr8-unicode-units](https://github.com/ltr8-io/ltr8-unicode-units), needs
  `alloc` too, so a `no_std` program that uses this library has a global allocator.

## Building

```sh
./scripts/fetch-references.sh    # the conformance suite the tests read, from the hub
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
cargo test --locked
RUSTDOCFLAGS="-D warnings" cargo doc --locked --no-deps
cargo build --locked --target thumbv7m-none-eabi
./scripts/test-lowest.sh    # the tests, on the oldest serde_json that Cargo.toml admits
```

The build for `thumbv7m-none-eabi` needs `rustup target add thumbv7m-none-eabi`. The tests make a
text of 1 GiB of zero bytes, which is never touched. The suite is read from the hub at the commit
the script pins, by the reader of case format version 3 that the Rust ports share, in
`tests/reader/`; its tests run the hub's tool, which needs Python 3.13 or later, named by
`LTR8_HUB_TOOLS_PYTHON` where `python3` is older.

## Issues and contributions

Every port of the project answers the same questions. The ports agree on `MAJOR.MINOR`, and the
patch is each port's own, so every port at `1.0.x` gives the answers of the suite at `1.0`, but for
the [differences the hub
lists](https://github.com/ltr8-io/ltr8-jsonpointer/blob/main/docs/differences.md).

A problem with this library, or with the project, is reported at the hub's
[issues](https://github.com/ltr8-io/ltr8-jsonpointer/issues), whichever port it concerns. Pull
requests are not accepted here: the ports must answer alike, so a change is made by the project
across every port at once, from an issue at the hub, which a pull request to one port cannot do.
The hub's [CONTRIBUTING.md](https://github.com/ltr8-io/ltr8-jsonpointer/blob/main/CONTRIBUTING.md)
gives the policy in full.

## Origin

`ltr8-jsonpointer` is written for [TSON](https://tson.io) (Typed Schema Object Notation), which
addresses its values by JSON Pointer. It knows nothing of TSON and is useful without it. This port
was written from the hub's documents, its
[surface](https://github.com/ltr8-io/ltr8-jsonpointer/blob/main/docs/surface.md) and its
[differences](https://github.com/ltr8-io/ltr8-jsonpointer/blob/main/docs/differences.md); from its
conformance suite and the suite's
[contract](https://github.com/ltr8-io/ltr8-jsonpointer/blob/main/conformance/cases/README.md); and
from the standard, RFC 6901, with RFC 3986 for the fragment.

## Licence

Copyright (c) 2026, [Litterat Pty Ltd](https://litterat.io).

Apache License 2.0; see
[LICENSE](https://github.com/ltr8-io/ltr8-jsonpointer-rust/blob/main/LICENSE).
