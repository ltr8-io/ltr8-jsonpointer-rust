use core::error::Error;
use core::fmt;

/// Why a text is refused as no pointer and no fragment.
///
/// A minor version may add a reason; a caller that matches every reason keeps a default arm.
///
/// A reason and its index name the same place in every port of the project. Here the index counts
/// bytes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Reason {
    /// A byte that the grammar of a fragment does not admit. Only a fragment gives it.
    Character,
    /// A `%` that is not followed by two hexadecimal digits, at the end of the text too. Only a
    /// fragment gives it.
    Percent,
    /// Octets that are not well-formed UTF-8, or in a fragment the octets that it stands for. The
    /// index is the first octet of the sequence that is not, which in a fragment is the byte that
    /// writes it, the `%` where it is encoded.
    Encoding,
    /// A pointer that is not empty and does not begin with `/`. The index is 0.
    Start,
    /// A `~` that is not followed by `0` or `1`, at the end of the text too. The index is the `~`,
    /// which in a fragment is the byte that writes it, the `%` of a `%7E`.
    Escape,
}

/// The bound of a length that a text breaks.
///
/// A minor version may add a constraint; a caller that matches every one keeps a default arm.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum Constraint {
    /// The text is shorter than `min_length`, in code points.
    MinLength,
    /// The text is longer than `max_length` in code points, which is 1,024 for a pointer and 8,192
    /// for a fragment where it is not set.
    MaxLength,
}

/// A text refused, or a text or a pointer of a length that a format's options refuse: what every
/// read and write of a [`JsonPointerFormat`](crate::JsonPointerFormat) answers when it refuses.
///
/// It holds nothing of the text or of the pointer, so it is safe to log: a reason and an index, or
/// which bound was broken, the length counted and the bound. A caller that wants an error of its
/// own makes it from this one at the call, with `map_err` or a `From` of its own, where it holds
/// the text and the format.
///
/// Both variants are `#[non_exhaustive]`, so that a member can be added to either, and a program
/// cannot make one:
///
/// ```compile_fail,E0639
/// use ltr8_jsonpointer::{JsonPointerParserError, Reason};
/// let _ = JsonPointerParserError::Syntax { reason: Reason::Start, index: 0 };
/// ```
///
/// ```compile_fail,E0639
/// use ltr8_jsonpointer::{Constraint, JsonPointerParserError};
/// let constraint = Constraint::MaxLength;
/// let _ = JsonPointerParserError::Length { constraint, count: 2, bound: 1 };
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum JsonPointerParserError {
    /// The text is no pointer, or no fragment.
    ///
    /// A read gives it, and a write of a text ([`write_str`](crate::JsonPointerFormat::write_str)),
    /// which judges the text as a read does. A write of a pointer or of tokens never gives it.
    #[non_exhaustive]
    Syntax {
        /// What is wrong.
        reason: Reason,
        /// Where, in bytes from the start of the text given, which stands before a character.
        index: usize,
    },
    /// The text read, or the text a write would append, is of a length that the format's options
    /// refuse, whatever else is wrong with it.
    #[non_exhaustive]
    Length {
        /// Which bound is broken: `MinLength` or `MaxLength`.
        constraint: Constraint,
        /// The length, in code points: of the text a read was given, counted only for this
        /// error, or of the text a write would have appended.
        count: u64,
        /// The bound in force, in code points: the format's `min_length` or `max_length`.
        bound: u64,
    },
}

impl fmt::Display for JsonPointerParserError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Syntax { reason, index } => match reason {
                Reason::Character => {
                    write!(
                        f,
                        "a character that a fragment does not hold, at byte {index}"
                    )
                }
                Reason::Percent => write!(
                    f,
                    "a percent sign without two hexadecimal digits, at byte {index}"
                ),
                Reason::Encoding => write!(f, "octets that are not UTF-8, from byte {index}"),
                Reason::Start => write!(
                    f,
                    "a pointer that is not empty does not start with a slash, at byte {index}"
                ),
                Reason::Escape => {
                    write!(f, "a tilde that is not followed by 0 or 1, at byte {index}")
                }
            },
            Self::Length {
                constraint,
                count,
                bound,
            } => match constraint {
                Constraint::MinLength => write!(
                    f,
                    "the text is {count} {}, shorter than min_length, {bound}",
                    code_points(*count)
                ),
                Constraint::MaxLength => write!(
                    f,
                    "the text is {count} {}, longer than max_length, {bound}",
                    code_points(*count)
                ),
            },
        }
    }
}

impl Error for JsonPointerParserError {}

/// The unit of a count, in the singular for one.
fn code_points(count: u64) -> &'static str {
    if count == 1 {
        "code point"
    } else {
        "code points"
    }
}

/// Options that make no format. Its message says why.
///
/// Its field is private, so that a program cannot make one, and a reason can be added:
///
/// ```compile_fail,E0423
/// let _ = ltr8_jsonpointer::BuildError("no reason");
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct BuildError(pub(crate) &'static str);

impl fmt::Display for BuildError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(self.0)
    }
}

impl Error for BuildError {}
