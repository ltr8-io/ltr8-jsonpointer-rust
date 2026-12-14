use crate::error::{BuildError, Constraint, JsonPointerError};
use crate::pointer::JsonPointer;
use crate::read::{self, Kind};

/// 1,024 octets of UTF-8, the longest pointer's text that a read admits where no option says
/// otherwise.
const POINTER_MAX: usize = 1024;
/// 8,192 octets, the same for a fragment.
const FRAGMENT_MAX: usize = 8192;
/// 8,192 octets, the most that any option of a pointer's parser may be.
const POINTER_BOUND: usize = 8 * POINTER_MAX;
/// 65,536 octets, the same for a fragment's.
const FRAGMENT_BOUND: usize = 8 * FRAGMENT_MAX;

/// The parser that [`JsonPointer::parse`] and the others of that type read with.
pub(crate) const POINTER: JsonPointerParser = JsonPointerParser::new(Kind::Pointer);
/// The parser that [`JsonPointer::parse_fragment`] and the others read with.
pub(crate) const FRAGMENT: JsonPointerParser = JsonPointerParser::new(Kind::Fragment);

/// A reader of a pointer's text, or of a URI fragment identifier, whose options limit the length
/// of the text.
///
/// The length is the octets of the text's UTF-8, as the text is written, so `~0` counts two and in
/// a fragment `%C3%A9` counts six. It is judged before any byte is read. The options are the
/// library's and no standard's, since RFC 6901 bounds no pointer and RFC 3986 no fragment:
///
/// | Option | Admits | Where it is not set | Upper bound, pointer | Upper bound, fragment |
/// |---|---|---|---|---|
/// | `min_length` | a text of at least this length | any length | 8,192 | 65,536 |
/// | `max_length` | a text of at most this length | 1,024, or 8,192 for a fragment | 8,192 | 65,536 |
///
/// The empty text is a pointer, so a `max_length` of 0 admits it and nothing more. Options make no
/// parser in two cases: a `max_length` above its upper bound, which is not allowed, and a
/// `min_length` above the `max_length` set or by default, which admits nothing.
///
/// A text of a length that an option refuses is refused for that, whatever else is wrong with it,
/// as a [`JsonPointerError::Constraint`] that names the option and has no index.
///
/// Two parsers are equal when they read the same kind of text and were made of the same options. A
/// `max_length` that is given as the default makes a parser that admits what one with none admits,
/// and is not equal to it.
///
/// ```
/// use ltr8_jsonpointer::JsonPointerParser;
///
/// // A pointer of 4,096 octets at most, past the default of 1,024.
/// let parser = JsonPointerParser::builder().max_length(4096).build()?;
/// assert!(parser.is_valid("/a/b"));
/// # Ok::<(), ltr8_jsonpointer::BuildError>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct JsonPointerParser {
    kind: Kind,
    min_length: Option<usize>,
    max_length: Option<usize>,
}

/// The options of a [`JsonPointerParser`], set one at a time. A setter that is called twice keeps
/// the second.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[must_use]
pub struct JsonPointerParserBuilder {
    parser: JsonPointerParser,
}

impl JsonPointerParser {
    const fn new(kind: Kind) -> Self {
        Self {
            kind,
            min_length: None,
            max_length: None,
        }
    }

    /// Begins a parser of a pointer's text whose options are set one at a time.
    pub const fn builder() -> JsonPointerParserBuilder {
        JsonPointerParserBuilder {
            parser: Self::new(Kind::Pointer),
        }
    }

    /// Begins a parser of a URI fragment identifier, written without its `#`, whose options are
    /// set one at a time.
    pub const fn fragment_builder() -> JsonPointerParserBuilder {
        JsonPointerParserBuilder {
            parser: Self::new(Kind::Fragment),
        }
    }

    /// Reads the text to a pointer.
    ///
    /// A text is anything that gives its bytes, a `str` or octets that may be no UTF-8, which are
    /// refused for [`Reason::Encoding`](crate::Reason::Encoding) where they are not. A range of a
    /// larger text is read from a slice of it, and an index counts from the slice's start.
    ///
    /// # Errors
    ///
    /// The text is of a length that the options refuse, or it is not of the kind that the parser
    /// reads. The length is judged first, and then the layers in this order, the first fault of
    /// the lowest being the one given: the grammar of a fragment, the encoding, the pointer.
    pub fn parse<T: AsRef<[u8]> + ?Sized>(
        &self,
        text: &T,
    ) -> Result<JsonPointer, JsonPointerError> {
        let text = text.as_ref();
        self.check(text)?;
        read::text(self.kind, text)
            .map(JsonPointer::from_judged)
            .map_err(syntax)
    }

    /// Whether the text is one that [`parse`](Self::parse) reads. It makes no pointer, and
    /// allocates nothing.
    #[must_use]
    pub fn is_valid<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> bool {
        self.check(text.as_ref()).is_ok()
    }

    /// Judges the length and then the text. The length is judged first, from the number alone.
    fn check(&self, text: &[u8]) -> Result<(), JsonPointerError> {
        if let Some(constraint) = self.violation(text.len()) {
            return Err(JsonPointerError::Constraint { constraint });
        }
        read::check(self.kind, text).map_err(syntax)
    }

    /// The option that a length breaks, `min_length` first. It is given the length and no byte of
    /// the text, so a text of any size costs the same.
    fn violation(&self, length: usize) -> Option<Constraint> {
        let max = self.max_length.unwrap_or(match self.kind {
            Kind::Pointer => POINTER_MAX,
            Kind::Fragment => FRAGMENT_MAX,
        });
        if self.min_length.is_some_and(|min| length < min) {
            Some(Constraint::MinLength)
        } else if length > max {
            Some(Constraint::MaxLength)
        } else {
            None
        }
    }
}

impl JsonPointerParserBuilder {
    /// Admits a text of at least this many octets of UTF-8.
    pub const fn min_length(mut self, octets: usize) -> Self {
        self.parser.min_length = Some(octets);
        self
    }

    /// Admits a text of at most this many octets of UTF-8.
    pub const fn max_length(mut self, octets: usize) -> Self {
        self.parser.max_length = Some(octets);
        self
    }

    /// Makes the parser.
    ///
    /// # Errors
    ///
    /// Options make no parser in two cases: a `max_length` above 8,192 for a pointer and 65,536
    /// for a fragment, which is not allowed, and a `min_length` above the `max_length` set or by
    /// default, which admits nothing. The error says which, and names the first it finds.
    pub const fn build(self) -> Result<JsonPointerParser, BuildError> {
        let JsonPointerParser {
            kind,
            min_length,
            max_length,
        } = self.parser;
        let (default, bound, above) = match kind {
            Kind::Pointer => (
                POINTER_MAX,
                POINTER_BOUND,
                "max_length is above 8192, the most for a pointer",
            ),
            Kind::Fragment => (
                FRAGMENT_MAX,
                FRAGMENT_BOUND,
                "max_length is above 65536, the most for a fragment",
            ),
        };
        let max = match max_length {
            Some(max) => max,
            None => default,
        };
        if max > bound {
            return Err(BuildError(above));
        }
        if let Some(min) = min_length {
            if min > max {
                return Err(BuildError("min_length is above max_length"));
            }
        }
        Ok(self.parser)
    }
}

fn syntax((reason, index): read::Fault) -> JsonPointerError {
    JsonPointerError::Syntax { reason, index }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The length is judged from a number alone: `violation` is given no byte, so no option can
    /// depend on what the text holds, and a length that no memory holds is judged at once.
    #[test]
    fn the_length_is_judged_from_the_number_alone() {
        let pointer = JsonPointerParser::builder().min_length(3).max_length(10);
        let pointer = pointer.build().unwrap();
        let fragment = JsonPointerParser::fragment_builder().build().unwrap();
        let table = [
            (pointer, 2, Some(Constraint::MinLength)),
            (pointer, 3, None),
            (pointer, 10, None),
            (pointer, 11, Some(Constraint::MaxLength)),
            (pointer, usize::MAX, Some(Constraint::MaxLength)),
            (POINTER, 1024, None),
            (POINTER, 1025, Some(Constraint::MaxLength)),
            (fragment, 8192, None),
            (fragment, 8193, Some(Constraint::MaxLength)),
            (fragment, usize::MAX, Some(Constraint::MaxLength)),
        ];
        for (parser, length, expected) in table {
            assert_eq!(parser.violation(length), expected, "{length}");
        }
    }
}
