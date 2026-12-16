use alloc::borrow::Cow;
use alloc::string::String;
use core::fmt;
use core::str::FromStr;

use crate::error::JsonPointerParserError;
use crate::parser::{FRAGMENT, POINTER};
use crate::read::is_fragment_character;

/// A JSON Pointer, RFC 6901: the empty pointer, which is the whole document, or reference tokens
/// each after a `/`, in which `~0` stands for `~` and `~1` for `/`.
///
/// It holds the text, which is one for each pointer, so two pointers are equal where their texts
/// are, and the empty text is the pointer of no token. The tokens are decoded when they are asked
/// for. No pointer is made of text that is no pointer.
///
/// A pointer is made by a read, which holds the text to a length ([`JsonPointerParser`](
/// crate::JsonPointerParser)), or by [`from_tokens`](Self::from_tokens) and
/// [`child`](Self::child), which hold none, as no writer does.
///
/// Its field is private, so that a program cannot make one that is no pointer:
///
/// ```compile_fail,E0451
/// let _ = ltr8_jsonpointer::JsonPointer { text: String::from("abc") };
/// ```
#[derive(Debug, Clone, Default, PartialEq, Eq, Hash)]
pub struct JsonPointer {
    text: String,
}

impl JsonPointer {
    /// A pointer made of text that a read has judged.
    pub(crate) fn from_judged(text: String) -> Self {
        Self { text }
    }

    /// The pointer of these tokens, each written with `~` as `~0` and `/` as `~1`. It refuses
    /// nothing, since a token is a `str` and holds no lone surrogate, and it holds the pointer to
    /// no length.
    ///
    /// ```
    /// use ltr8_jsonpointer::JsonPointer;
    ///
    /// let pointer = JsonPointer::from_tokens(["a/b", "m~n", ""]);
    /// assert_eq!(pointer.as_str(), "/a~1b/m~0n/");
    /// ```
    pub fn from_tokens<I>(tokens: I) -> Self
    where
        I: IntoIterator,
        I::Item: AsRef<str>,
    {
        let mut pointer = Self::default();
        for token in tokens {
            pointer.push(token.as_ref());
        }
        pointer
    }

    /// The tokens, decoded, in order: none for the empty pointer. A token that holds no `~` is
    /// borrowed from the pointer.
    ///
    /// ```
    /// use ltr8_jsonpointer::JsonPointer;
    ///
    /// let pointer = JsonPointer::parse("/a~1b/m~0n")?;
    /// let tokens: Vec<_> = pointer.tokens().collect();
    /// assert_eq!(tokens, ["a/b", "m~n"]);
    /// # Ok::<(), ltr8_jsonpointer::JsonPointerParserError>(())
    /// ```
    pub fn tokens(&self) -> impl Iterator<Item = Cow<'_, str>> {
        let mut rest = self.text.as_str();
        core::iter::from_fn(move || {
            let tail = rest.strip_prefix('/')?;
            let end = tail.find('/').unwrap_or(tail.len());
            let (token, after) = tail.split_at(end);
            rest = after;
            Some(unescape(token))
        })
    }

    /// The pointer without its last token, or `None` for the pointer of no token.
    #[must_use]
    pub fn parent(&self) -> Option<Self> {
        let last = self.text.rfind('/')?;
        Some(Self {
            text: String::from(&self.text[..last]),
        })
    }

    /// The pointer with one more token. It refuses nothing, and holds the pointer to no length.
    #[must_use]
    pub fn child(&self, token: &str) -> Self {
        let mut child = self.clone();
        child.push(token);
        child
    }

    /// Reads a pointer's text, which is empty or each token after a `/`, and holds it to the
    /// default maximum length of 1,024 code points.
    ///
    /// A text is anything that gives its bytes, as [`JsonPointerParser::parse`](
    /// crate::JsonPointerParser::parse) says, which is the read with options.
    ///
    /// # Errors
    ///
    /// The text is longer than 1,024 code points, or it is no pointer: a lone surrogate cannot be in a
    /// `str`, but octets that are no UTF-8 are refused.
    pub fn parse<T: AsRef<[u8]> + ?Sized>(text: &T) -> Result<Self, JsonPointerParserError> {
        POINTER.parse(text)
    }

    /// Reads a URI fragment identifier, without its `#`: RFC 3986's `fragment`, whose octets it
    /// stands for are a pointer's text. The text is held to the default maximum length of 8,192
    /// code points. Any octet may be percent-encoded.
    ///
    /// ```
    /// use ltr8_jsonpointer::JsonPointer;
    ///
    /// let pointer = JsonPointer::parse_fragment("/c%25d/e%5Ef")?;
    /// assert_eq!(pointer.as_str(), "/c%d/e^f");
    /// # Ok::<(), ltr8_jsonpointer::JsonPointerParserError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// The text is longer than 8,192 code points, or it is no fragment of a pointer.
    pub fn parse_fragment<T: AsRef<[u8]> + ?Sized>(
        text: &T,
    ) -> Result<Self, JsonPointerParserError> {
        FRAGMENT.parse(text)
    }

    /// Whether [`parse`](Self::parse) reads the text. It makes no pointer.
    #[must_use]
    pub fn is_valid<T: AsRef<[u8]> + ?Sized>(text: &T) -> bool {
        POINTER.is_valid(text)
    }

    /// Whether [`parse_fragment`](Self::parse_fragment) reads the text.
    #[must_use]
    pub fn is_valid_fragment<T: AsRef<[u8]> + ?Sized>(text: &T) -> bool {
        FRAGMENT.is_valid(text)
    }

    /// The pointer's text. Its UTF-8 octets are `as_str().as_bytes()`.
    #[must_use]
    pub fn as_str(&self) -> &str {
        &self.text
    }

    /// The pointer as a URI fragment identifier, without the `#`, in the spelling with the fewest
    /// encodings: each octet of the text's UTF-8 that the grammar admits is itself, and every
    /// other is `%` and two upper-case hexadecimal digits.
    ///
    /// ```
    /// use ltr8_jsonpointer::JsonPointer;
    ///
    /// let pointer = JsonPointer::from_tokens(["c%d", "e^f", "\u{e9}"]);
    /// assert_eq!(pointer.to_fragment(), "/c%25d/e%5Ef/%C3%A9");
    /// ```
    #[must_use]
    pub fn to_fragment(&self) -> String {
        const DIGITS: &[u8; 16] = b"0123456789ABCDEF";
        let mut fragment = String::with_capacity(self.text.len());
        for &octet in self.text.as_bytes() {
            if is_fragment_character(octet) {
                fragment.push(char::from(octet));
            } else {
                fragment.push('%');
                fragment.push(char::from(DIGITS[usize::from(octet >> 4)]));
                fragment.push(char::from(DIGITS[usize::from(octet & 15)]));
            }
        }
        fragment
    }

    /// Writes a `/` and the token, escaped.
    fn push(&mut self, token: &str) {
        self.text.reserve(1 + token.len());
        self.text.push('/');
        for c in token.chars() {
            match c {
                '~' => self.text.push_str("~0"),
                '/' => self.text.push_str("~1"),
                other => self.text.push(other),
            }
        }
    }
}

impl fmt::Display for JsonPointer {
    /// Writes the pointer's text, padded to a width and cut to a precision as a `String` is.
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.pad(&self.text)
    }
}

impl FromStr for JsonPointer {
    type Err = JsonPointerParserError;

    /// The same read as [`JsonPointer::parse`].
    fn from_str(text: &str) -> Result<Self, Self::Err> {
        Self::parse(text)
    }
}

/// A token of a pointer that has been judged, decoded: `~0` is `~` and `~1` is `/`.
fn unescape(token: &str) -> Cow<'_, str> {
    if !token.contains('~') {
        return Cow::Borrowed(token);
    }
    let mut decoded = String::with_capacity(token.len());
    let mut rest = token;
    while let Some(at) = rest.find('~') {
        decoded.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        // A tilde of a judged pointer is followed by 0 or 1, which are one byte each.
        decoded.push(if after.starts_with('0') { '~' } else { '/' });
        rest = after.get(1..).unwrap_or("");
    }
    decoded.push_str(rest);
    Cow::Owned(decoded)
}
