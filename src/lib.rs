//! Reads and writes JSON Pointers, RFC 6901, as text, and their URI fragment identifiers.
//!
//! - [`JsonPointer`] is a pointer. It is read by [`JsonPointer::parse`] and
//!   [`JsonPointer::parse_fragment`], made of tokens by [`JsonPointer::from_tokens`], and written
//!   by [`JsonPointer::as_str`] and [`JsonPointer::to_fragment`].
//! - [`JsonPointerParser`] reads one of the two kinds of text under a limit of length.
//! - [`JsonPointerParserError`] says why a text is refused, and where.
//! - [`is_array_index`], [`array_index`] and [`is_after_last`] answer what section 4 says of a
//!   token.
//!
//! The library evaluates no pointer against a document. Section 4's evaluation and section 7's
//! error handling are an application's. Its one dependency is ltr8-unicode-units, which counts the
//! length in code points and judges UTF-8. It is `no_std` and needs `alloc`, which the library and
//! ltr8-unicode-units both use.
//!
//! ```
//! use ltr8_jsonpointer::JsonPointer;
//!
//! let pointer = JsonPointer::parse("/foo/0")?;
//! assert_eq!(pointer.tokens().collect::<Vec<_>>(), ["foo", "0"]);
//! assert_eq!(pointer.to_fragment(), "/foo/0");
//! # Ok::<(), ltr8_jsonpointer::JsonPointerParserError>(())
//! ```

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

mod error;
mod parser;
mod pointer;
mod read;
mod token;

pub use error::{BuildError, Constraint, JsonPointerParserError, Reason};
pub use parser::{JsonPointerParser, JsonPointerParserBuilder};
pub use pointer::JsonPointer;
pub use token::{array_index, is_after_last, is_array_index};

/// Runs the examples of the README as tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
