//! Reads and writes JSON Pointers, RFC 6901, as text, and their URI fragment identifiers.
//!
//! - [`JsonPointerFormat`] reads a pointer's text or a URI fragment identifier, and writes a
//!   pointer as one, under bounds on the length: [`JsonPointerFormat::STANDARD`] and
//!   [`JsonPointerFormat::FRAGMENT`] are the two forms of no other option, and
//!   [`JsonPointerFormat::builder`] makes another.
//! - [`JsonPointer`] is a pointer, made of tokens by [`JsonPointer::from_tokens`], and its text and
//!   fragment are [`JsonPointer::as_str`] and [`JsonPointer::to_fragment`].
//! - [`JsonPointerParserError`] says why a text is refused, and where, or why a write is.
//! - [`is_array_index`], [`array_index`] and [`is_after_last`] answer what section 4 says of a
//!   token.
//!
//! The library evaluates no pointer against a document. Section 4's evaluation and section 7's
//! error handling are an application's. Its one dependency is ltr8-unicode-units, which counts the
//! length in code points and judges UTF-8. It is `no_std` and needs `alloc`, which the library and
//! ltr8-unicode-units both use.
//!
//! ```
//! use ltr8_jsonpointer::JsonPointerFormat;
//!
//! let pointer = JsonPointerFormat::STANDARD.read("/foo/0")?;
//! assert_eq!(pointer.tokens().collect::<Vec<_>>(), ["foo", "0"]);
//! assert_eq!(pointer.to_fragment(), "/foo/0");
//! # Ok::<(), ltr8_jsonpointer::JsonPointerParserError>(())
//! ```

#![no_std]
#![forbid(unsafe_code)]

extern crate alloc;

mod error;
mod format;
mod pointer;
mod read;
mod sink;
mod token;

pub use error::{BuildError, Constraint, JsonPointerParserError, Reason};
pub use format::{Form, JsonPointerFormat, JsonPointerFormatBuilder};
pub use pointer::JsonPointer;
pub use sink::Sink;
pub use token::{array_index, is_after_last, is_array_index};

/// Runs the examples of the README as tests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct Readme;
