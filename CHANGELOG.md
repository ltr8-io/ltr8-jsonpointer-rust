# Changelog

What each version of `ltr8-jsonpointer` changed. Its `MAJOR.MINOR` is the project's, the same in
every port; its patch is this port's own.

## 1.1.0 - YYYY-MM-DD

The parser is replaced by a format, one value that reads a pointer and writes it under the same
options (Refs ltr8-io/ltr8-io-standards#99). Each break below is against 1.0.0.

The tests read the hub's suite at version 3 of the case format, through the reader the Rust ports
share. The published crate is unchanged by it.

Removed:

- `JsonPointerParser` and `JsonPointerParserBuilder`, with `builder()`, `fragment_builder()`,
  `parse` and `is_valid`.
- `JsonPointer::parse`, `parse_fragment`, `is_valid` and `is_valid_fragment`. `FromStr` stays, as
  the read of `JsonPointerFormat::STANDARD`.
- `JsonPointerParserError::Constraint`, which is now `Length`.

Added:

- `JsonPointerFormat`, `Copy` and `const`: `STANDARD` and `FRAGMENT`, the two forms of no other
  option, and `builder()`, a `JsonPointerFormatBuilder` with `form`, `min_length` and `max_length`,
  whose `build()` answers a `BuildError` for options that admit nothing. `form()`, `min_length()`
  and `max_length()` answer the options in force, the defaults included, and two formats are equal
  where those are.
- `Form`, `Text` or `Fragment`.
- The reads `read`, `read_str`, the text as given and borrowed, and `read_value`, a fold over the
  tokens, decoded, from a start given; `try_read`, `try_read_str` and `try_read_value`, which answer
  `None` and make no error; and `is_valid`. Each takes a `str` or octets, and a range is a slice.
- The writes `write`, of a pointer, `write_parts`, of tokens, and `write_str`, of a text as given,
  into a `String` or a `Vec<u8>`, and `is_writable`, `is_writable_parts` and `is_writable_str`.
  `Sink` is the sealed trait of the two sinks.
- `JsonPointerParserError::Length { constraint, count, bound }`: which bound, the length counted in
  code points, and the bound.

Changed:

- `min_length` and `max_length` take a `u64`, and were a `usize`; the bound of a length refusal is
  a `u64`, and was an `Option<usize>`.
- A write is held to the format's `min_length` and `max_length`, by the length of the text it would
  append, as a read is: `JsonPointerFormat::STANDARD` refuses to write a pointer of more than 1,024
  code points. `as_str`, `to_fragment` and `Display` are held to no bound.
- A format given its default `max_length`, or a `min_length` of 0, is equal to one given none.
- A refusal's message names the length and the bound: "the text is 4 code points, longer than
  max_length, 3".

## 1.0.0 - 2026-12-17

The first release. It reads and writes the JSON Pointers of RFC 6901, as a pointer's text and as
a URI fragment identifier without its `#`, strictly (Refs ltr8-io/ltr8-jsonpointer#20).

- `JsonPointer`, a struct that holds the pointer's text: `parse`, `parse_fragment`, `is_valid`,
  `is_valid_fragment` and `FromStr`; `from_tokens`, `tokens`, `parent` and `child`; `as_str`,
  `Display` and `to_fragment`. A read takes a `str` or bytes that may be no UTF-8, and its index
  counts bytes.
- `JsonPointerParser`, made by `builder()` or `fragment_builder()` with `min_length` and
  `max_length`, `const`, and `BuildError` for options that make no parser. Every read holds its
  text to a length in code points: 1,024 for a pointer and 8,192 for a fragment by default, and
  8,192 and 65,536 at most. Each maximal subpart of octets that are no UTF-8 counts one (Refs
  ltr8-io/ltr8-jsonpointer#12, ltr8-io/ltr8-jsonpointer#28).
- `JsonPointerParserError`, the one type of a refusal and `#[non_exhaustive]`: `Syntax` with a
  `Reason` and an `index`, and `Constraint` with a `Constraint` and its `bound`, the figure the
  length was held to (Refs ltr8-io/ltr8-jsonpointer#42). A refusal holds nothing of the text, and
  is safe to log (Refs ltr8-io/ltr8-jsonpointer#31). A later version may add a kind, a reason or a
  constraint, so a `match` keeps an arm for the rest.
- `is_array_index`, `array_index`, to 2^53 - 1, and `is_after_last`, the questions RFC 6901
  section 4 asks of a token.
- It needs `alloc` and not the standard library, and depends on ltr8-unicode-units 1.0 alone, which
  counts the length and judges UTF-8.
