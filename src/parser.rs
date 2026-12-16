use ltr8_unicode_units::{is_longer_than_code_points_bytes, is_shorter_than_code_points_bytes};

use crate::error::{BuildError, Constraint, JsonPointerParserError};
use crate::pointer::JsonPointer;
use crate::read::{self, Kind};

/// 1,024 code points, the longest pointer's text that a read admits where no option says
/// otherwise.
const POINTER_MAX: usize = 1024;
/// 8,192 code points, the same for a fragment.
const FRAGMENT_MAX: usize = 8192;
/// 8,192 code points, the most that any option of a pointer's parser may be.
const POINTER_BOUND: usize = 8 * POINTER_MAX;
/// 65,536 code points, the same for a fragment's.
const FRAGMENT_BOUND: usize = 8 * FRAGMENT_MAX;

/// The parser that [`JsonPointer::parse`] and the others of that type read with.
pub(crate) const POINTER: JsonPointerParser = JsonPointerParser::new(Kind::Pointer);
/// The parser that [`JsonPointer::parse_fragment`] and the others read with.
pub(crate) const FRAGMENT: JsonPointerParser = JsonPointerParser::new(Kind::Fragment);

/// A reader of a pointer's text, or of a URI fragment identifier, whose options limit the length
/// of the text.
///
/// The length is the code points of the text, as the text is written, so `~0` counts two and in a
/// fragment `%C3%A9` counts six. A character is one however many octets it has, and each maximal
/// subpart of octets that are no UTF-8 is one (section 3.9 of the Unicode Standard). It is judged
/// before the text's form is, by ltr8-unicode-units, which reads nothing of a text that its size
/// settles and no more of another than the answer needs. The options are the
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
/// as a [`JsonPointerParserError::Constraint`] that names the option and has no index.
///
/// Two parsers are equal when they read the same kind of text and were made of the same options. A
/// `max_length` that is given as the default makes a parser that admits what one with none admits,
/// and is not equal to it.
///
/// ```
/// use ltr8_jsonpointer::JsonPointerParser;
///
/// // A pointer of 4,096 code points at most, past the default of 1,024.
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
    ) -> Result<JsonPointer, JsonPointerParserError> {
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

    /// Judges the length and then the text. The length is judged first.
    fn check(&self, text: &[u8]) -> Result<(), JsonPointerParserError> {
        if let Some(constraint) = self.violation(text) {
            let bound = match constraint {
                Constraint::MinLength => self.min_length,
                _ => Some(self.max()),
            };
            return Err(JsonPointerParserError::Constraint { constraint, bound });
        }
        read::check(self.kind, text).map_err(syntax)
    }

    /// The most code points a text may hold: `max_length`, or the default of the kind.
    const fn max(&self) -> usize {
        match self.max_length {
            Some(max) => max,
            None => match self.kind {
                Kind::Pointer => POINTER_MAX,
                Kind::Fragment => FRAGMENT_MAX,
            },
        }
    }

    /// The option that the text's length in code points breaks, `min_length` first.
    /// ltr8-unicode-units counts no more of it than the answer needs: nothing where its size in
    /// octets settles it.
    fn violation(&self, text: &[u8]) -> Option<Constraint> {
        let max = self.max();
        if self
            .min_length
            .is_some_and(|min| is_shorter_than_code_points_bytes(text, min))
        {
            Some(Constraint::MinLength)
        } else if is_longer_than_code_points_bytes(text, max) {
            Some(Constraint::MaxLength)
        } else {
            None
        }
    }
}

impl JsonPointerParserBuilder {
    /// Admits a text of at least this many code points.
    pub const fn min_length(mut self, code_points: usize) -> Self {
        self.parser.min_length = Some(code_points);
        self
    }

    /// Admits a text of at most this many code points.
    pub const fn max_length(mut self, code_points: usize) -> Self {
        self.parser.max_length = Some(code_points);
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

fn syntax((reason, index): read::Fault) -> JsonPointerParserError {
    JsonPointerParserError::Syntax { reason, index }
}

#[cfg(test)]
mod tests {
    use alloc::vec;
    use alloc::vec::Vec;

    use super::*;

    /// The length is judged in code points, by the text: a character of any width is one, and each
    /// maximal subpart of octets that are no UTF-8 is one.
    #[test]
    fn the_length_is_judged_in_code_points() {
        let pointer = JsonPointerParser::builder().min_length(3).max_length(10);
        let pointer = pointer.build().unwrap();
        let fragment = JsonPointerParser::fragment_builder().build().unwrap();
        let wide = |character: &str, count: usize| character.repeat(count).into_bytes();
        let table: [(JsonPointerParser, Vec<u8>, Option<Constraint>); 12] = [
            (pointer, b"ab".to_vec(), Some(Constraint::MinLength)),
            (pointer, wide("\u{1F600}", 2), Some(Constraint::MinLength)),
            (pointer, b"abc".to_vec(), None),
            (pointer, wide("\u{1F600}", 3), None),
            (pointer, wide("\u{1F600}", 10), None),
            (pointer, wide("\u{1F600}", 11), Some(Constraint::MaxLength)),
            (pointer, [0xE2, 0x82].repeat(10), None),
            (
                pointer,
                [0xE2, 0x82].repeat(11),
                Some(Constraint::MaxLength),
            ),
            (pointer, vec![0x80; 11], Some(Constraint::MaxLength)),
            (POINTER, wide("\u{20AC}", 1024), None),
            (POINTER, wide("\u{20AC}", 1025), Some(Constraint::MaxLength)),
            (fragment, vec![b'a'; 8193], Some(Constraint::MaxLength)),
        ];
        for (parser, text, expected) in table {
            assert_eq!(parser.violation(&text), expected, "{} octets", text.len());
        }
    }
}
