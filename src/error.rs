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

/// The option that the length of a text breaks.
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

/// A text refused, or a text of a length that a parser's options refuse.
///
/// A refusal holds nothing of the text, so it is safe to log.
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
/// let _ = JsonPointerParserError::Constraint { constraint: Constraint::MaxLength, bound: None };
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[non_exhaustive]
pub enum JsonPointerParserError {
    /// The text is no pointer, or no fragment.
    #[non_exhaustive]
    Syntax {
        /// What is wrong.
        reason: Reason,
        /// Where, in bytes from the start of what was read, which stands before a character.
        index: usize,
    },
    /// The text is of a length that the parser's options refuse, whatever else is wrong with it.
    #[non_exhaustive]
    Constraint {
        /// The option that is broken.
        constraint: Constraint,
        /// The figure the text's length was held to, in code points: `min_length` or
        /// `max_length`. It is the option's figure, and nothing of the text.
        bound: Option<usize>,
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
            Self::Constraint { constraint, .. } => match constraint {
                Constraint::MinLength => {
                    f.write_str("the text is shorter than min_length, in code points")
                }
                Constraint::MaxLength => {
                    f.write_str("the text is longer than max_length, in code points")
                }
            },
        }
    }
}

impl Error for JsonPointerParserError {}

/// Options that make no parser. Its message says why.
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
