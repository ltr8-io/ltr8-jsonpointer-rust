# Changelog

What each version of `ltr8-jsonpointer` changed. Its `MAJOR.MINOR` is the project's, the same in
every port; its patch is this port's own.

## Unreleased

- Changed: the enum of a refusal is `JsonPointerParserError`, the base of a parse's two kinds,
  `Syntax` and `Constraint`, and was `JsonPointerError` (Refs ltr8-io/ltr8-jsonpointer#42). It stays
  `#[non_exhaustive]`.
- Added: `Constraint` carries `bound: Option<usize>`, the figure a text's length was held to, in
  code points. A refusal still holds nothing of the text.
- Changed: the length limits count code points, and not octets, the figures as they were: 1,024 for
  a pointer and 8,192 for a fragment, raised to 8,192 and 65,536 at most. A character is one
  however many octets it has, and each maximal subpart of octets that are no UTF-8 is one. A text
  of characters beyond ASCII that was over a `max_length` in octets may now be read, and one that
  met a `min_length` in octets may now be refused for it. The messages of a refusal of an option
  say `in code points`. `JsonPointerParserBuilder::min_length` and `max_length` name their
  argument `code_points`.
- Changed: the library depends on ltr8-unicode-units 1.0, which counts the length and judges the
  UTF-8 of a pointer's text. Its own table of UTF-8 is gone, and so is the claim that the library
  needs no dependency. ltr8-unicode-units needs `alloc`, so a `no_std` program has a global
  allocator.
  Refs ltr8-io/ltr8-jsonpointer#28
- A refusal holds nothing of the text, and a test holds every refusing path. Refs
  ltr8-io/ltr8-jsonpointer#31

- Added: JSON Pointer, RFC 6901, read from its text and from its URI fragment identifier, strictly,
  and written as either, with a refusal that gives a reason and an index. A parser may limit the
  length of the text, with a `max_length` of 1,024 octets for a pointer and 8,192 for a fragment by
  default, and 8,192 and 65,536 at most, and a `min_length`. Three questions of a token are
  answered: whether it is an array index, its value to 2^53 - 1, and whether it is `-`.
  Refs ltr8-io/ltr8-jsonpointer#20
