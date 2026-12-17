# Changelog

What each version of `ltr8-jsonpointer` changed. Its `MAJOR.MINOR` is the project's, the same in
every port; its patch is this port's own.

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
