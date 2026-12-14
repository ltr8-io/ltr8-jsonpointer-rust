# Changelog

What each version of `ltr8-jsonpointer` changed. The versions are the project's, the same in every
port.

## Unreleased

- Added: JSON Pointer, RFC 6901, read from its text and from its URI fragment identifier, strictly,
  and written as either, with a refusal that gives a reason and an index. A parser may limit the
  length of the text, with a `max_length` of 1,024 octets for a pointer and 8,192 for a fragment by
  default, and 8,192 and 65,536 at most, and a `min_length`. Three questions of a token are
  answered: whether it is an array index, its value to 2^53 - 1, and whether it is `-`.
  Refs ltr8-io/ltr8-jsonpointer#20
