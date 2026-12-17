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
    Constraint, JsonPointer, JsonPointerParser, JsonPointerParserError, Reason, array_index,
};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    // A pointer holds its text. Its tokens are decoded when they are asked for.
    let pointer = JsonPointer::parse("/foo/a~1b/0")?;
    assert_eq!(pointer.tokens().collect::<Vec<_>>(), ["foo", "a/b", "0"]);
    assert_eq!(pointer.as_str(), "/foo/a~1b/0");
    assert_eq!(array_index("0"), Some(0));

    // One is made of tokens, and written as text or as a URI fragment, which has no `#` here.
    let made = JsonPointer::from_tokens(["c%d", "e^f", "\u{e9}"]);
    assert_eq!(made.as_str(), "/c%d/e^f/\u{e9}");
    assert_eq!(made.to_fragment(), "/c%25d/e%5Ef/%C3%A9");
    assert_eq!(JsonPointer::parse_fragment("/c%25d/e%5Ef/%C3%A9")?, made);

    // A text refused says why, and where in bytes.
    assert!(matches!(
        JsonPointer::parse("/a~2"),
        Err(JsonPointerParserError::Syntax { reason: Reason::Escape, index: 2, .. })
    ));

    // A parser with a limit: 16 code points at most, in a `static` if the program likes.
    static SHORT: JsonPointerParser = match JsonPointerParser::builder().max_length(16).build() {
        Ok(parser) => parser,
        Err(_) => panic!("no such parser"),
    };
    assert!(SHORT.is_valid("/a/b"));
    assert!(matches!(
        SHORT.parse("/a/b/c/d/e/f/g/h/i"),
        Err(JsonPointerParserError::Constraint { constraint: Constraint::MaxLength, .. })
    ));
    Ok(())
}
```

The pointer is a type of the library's own, since Rust has none: a struct that holds the text. One
text stands for one pointer, so two pointers are equal where their texts are, and the empty text is
the pointer of no token. Its field is private, so no pointer is made of a text that is no pointer.

## The public surface

| Name | What it does |
|---|---|
| `JsonPointer` | A pointer. `Clone`, `Eq`, `Hash`, `Default` (the pointer of no token), `Display`, `FromStr` |
| `JsonPointer::parse(text)` | Reads a pointer's text, or refuses it with a `JsonPointerParserError` |
| `JsonPointer::parse_fragment(text)` | Reads a URI fragment identifier, without its `#` |
| `JsonPointer::is_valid(text)`, `is_valid_fragment(text)` | Whether the read succeeds, and makes no pointer |
| `JsonPointer::from_tokens(tokens)` | A pointer of tokens, which refuses nothing |
| `pointer.tokens()` | The tokens decoded, an iterator of `Cow<str>`, borrowed where a token has no escape |
| `pointer.parent()` | The pointer without its last token, an `Option`: `None` for the pointer of no token |
| `pointer.child(token)` | The pointer with one more token, which refuses nothing |
| `pointer.as_str()`, `to_string()` | The text. Its UTF-8 octets are `as_str().as_bytes()` |
| `pointer.to_fragment()` | The fragment, a `String`, with the fewest percent-encodings |
| `JsonPointerParser::builder()`, `fragment_builder()` | Begin a parser of a pointer's text or of a fragment: `min_length(n)`, `max_length(n)`, then `build()` |
| `JsonPointerParser::parse(text)`, `is_valid(text)` | The two reads, under the options |
| `is_array_index(token)`, `array_index(token)`, `is_after_last(token)` | What section 4 says of a token |
| `JsonPointerParserError` | `Syntax { reason, index }` or `Constraint { constraint, bound }` |
| `Reason` | `Character`, `Percent`, `Encoding`, `Start`, `Escape` |
| `Constraint` | `MinLength`, `MaxLength` |
| `BuildError` | Options that make no parser, with a message that says why |

A text is anything that gives its bytes, borrowed: a `str`, a `String`, a slice of either, or octets
that may be no UTF-8, which are refused as `Encoding` where they are not. A range of a larger text
is read from a slice of it, and nothing is copied. An index counts bytes from the start of what is
given, and stands before a character. The same UTF-8 gives the same answer as a `str` and as octets.
A token is a `str`, which holds no lone surrogate, so making a pointer refuses nothing.
`JsonPointerParser` is `Copy` and `const`. The enums are `#[non_exhaustive]`: a minor version may
add a reason or a constraint, and a caller that matches every one keeps a default arm.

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
and 8,192 for a fragment where it is not set, and a parser can raise that to 8,192 and 65,536 at
most. The limits are the library's and no standard's, since RFC 6901 bounds no pointer and RFC 3986
no fragment. A text is counted as it is written, so `~0` counts two and in a fragment `%C3%A9`
counts six. A character is one code point however many octets it has, and each maximal subpart of
octets that are no UTF-8 is one (section 3.9 of the Unicode Standard); ltr8-unicode-units counts
them. A text longer than the upper bound is for a parser of one's own. Making a pointer of
tokens and writing one are not limited.

| Option | Admits | Where it is not set | Upper bound, pointer | Upper bound, fragment |
|---|---|---|---|---|
| `max_length` | a text of at most this length | 1,024, or 8,192 for a fragment | 8,192 | 65,536 |
| `min_length` | a text of at least this length | any length | 8,192 | 65,536 |

```rust
use ltr8_jsonpointer::{Constraint, JsonPointerParser, JsonPointerParserError};

fn main() -> Result<(), ltr8_jsonpointer::BuildError> {
    // A pointer of 4,096 code points at most, past the default of 1,024.
    let parser = JsonPointerParser::builder().max_length(4096).build()?;
    assert!(parser.is_valid(&format!("/{}", "a".repeat(2000))));
    // A text past the limit is refused for its length, not as malformed, whatever else is wrong.
    let refusal = parser.parse(&"~".repeat(5000)).unwrap_err();
    assert!(matches!(
        refusal,
        JsonPointerParserError::Constraint { constraint: Constraint::MaxLength, .. }
    ));
    Ok(())
}
```

The length is judged first, `min_length` before `max_length`, by ltr8-unicode-units, which reads
nothing of a text that its size in octets settles and no more of another than the answer needs. A
`JsonPointerParserError::Constraint` names the option and has no index, and its `bound` is the
figure the length was held to, in code points (`Some` of `min_length` or `max_length`), and nothing
of the text. `JsonPointerParserError` is the base of the two kinds; a later version may add a kind,
so a `match` on it keeps an arm for the rest. A malformed text is a
`JsonPointerParserError::Syntax`, and the two are told apart by the variant. The empty text is a
pointer, so a `max_length` of 0 admits it and nothing more.

Options make no parser in two cases, and `build` says why in a `BuildError`: a `max_length` above
its upper bound, which is not allowed, and a `min_length` above the `max_length` set or by default,
which admits nothing. A setter called twice keeps the second. An option is a `usize`, so a number
below 0 cannot be given. Two parsers are equal when they read the same kind of text and were made
of the same options.

## How much it costs

Measured with `examples/measure.rs`, a release build on one arm64 laptop that other work was
sharing, the best of five runs of 20 calls, at the greatest lengths the options admit. The times of
one run move by a tenth or more with the load.

| What | Text | Time | A byte |
|---|---|---:|---:|
| `parse`, 4,096 tokens of one character | 8,192 octets | 2.8 us | 0.34 ns |
| `parse`, one token | 8,192 octets | 2.8 us | 0.34 ns |
| `parse`, `~0~1` throughout | 8,190 octets | 2.8 us | 0.34 ns |
| `is_valid`, 4,096 tokens | 8,192 octets | 2.5 us | 0.3 ns |
| `parse_fragment`, 32,768 tokens | 65,536 octets | 220 us | 3.4 ns |
| `parse_fragment`, one token | 65,536 octets | 176 us | 2.7 ns |
| `parse_fragment`, `%C3%A9%41` throughout | 65,530 octets | 252 us | 3.8 ns |
| `is_valid_fragment`, the same | 65,530 octets | 193 us | 2.9 ns |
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
times a limit in octets costs a comparison on its length, 3.1 ns whatever its size, timed over two
million calls on a text of zero bytes that is never touched, with the answer shown after the clock
stops. A text between the limit and four times it in octets is now counted in code points, which
reads it as far as the count needs, and not judged on its length alone. A test holds the answer for
1 GiB of them, and a test holds no clock, so the cost is measured and not tested. `is_valid`
allocates nothing, and `parse` makes one `String` of the size of the pointer's text, which tests
count. The empty pointer allocates nothing.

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
./scripts/test-planted.sh   # the suite's reader fails on wrong answers planted in a copy
```

The build for `thumbv7m-none-eabi` needs `rustup target add thumbv7m-none-eabi`. The tests make a
text of 1 GiB of zero bytes, which is never touched. The suite is read from the hub at the commit
the script pins.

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
was written from the hub's documents and its conformance suite, and from RFC 6901.

## Licence

Copyright (c) 2026, [Litterat Pty Ltd](https://litterat.io).

Apache License 2.0; see [LICENSE](https://github.com/ltr8-io/ltr8-jsonpointer-rust/blob/main/LICENSE).
