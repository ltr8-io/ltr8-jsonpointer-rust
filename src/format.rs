use alloc::string::String;
use alloc::vec::Vec;
use core::str;

use ltr8_unicode_units::{
    code_point_length, is_longer_than_code_points_bytes, is_shorter_than_code_points_bytes,
};

use crate::error::{BuildError, Constraint, JsonPointerParserError, Reason};
use crate::pointer::JsonPointer;
use crate::read::{self, Kind, is_fragment_character};
use crate::sink::Sink;
use crate::sink::sealed::Append;

/// 1,024 code points, the longest pointer's text that a format admits where no option says
/// otherwise.
const TEXT_MAX: u64 = 1024;
/// 8,192 code points, the same for a fragment.
const FRAGMENT_MAX: u64 = 8192;
/// How many times its default an option of a length may be: 8,192 for a pointer, 65,536 for a
/// fragment.
const UPPER: u64 = 8;

/// Which text a format reads and writes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Default)]
pub enum Form {
    /// A pointer's text, RFC 6901 section 3: empty, or each token after a `/`.
    #[default]
    Text,
    /// A URI fragment identifier, RFC 6901 section 6, written without its `#`: RFC 3986's
    /// `fragment`, whose octets are a pointer's text in UTF-8.
    Fragment,
}

/// Reads a pointer's text, or a URI fragment identifier, and writes a pointer as one, under the
/// same options: one immutable value for both directions.
///
/// [`STANDARD`](Self::STANDARD) reads and writes a pointer's text and
/// [`FRAGMENT`](Self::FRAGMENT) a fragment, each of no other option. [`builder`](Self::builder)
/// makes another.
///
/// The options bound the length of the text in code points, as it is written, so `~0` counts two
/// and in a fragment `%C3%A9` counts six. A character is one however many octets it has, and each
/// maximal subpart of octets that are no UTF-8 is one (section 3.9 of the Unicode Standard). The
/// length is judged before the text's form is, by ltr8-unicode-units, which reads nothing of a text
/// that its size settles. The bounds are the library's and no standard's, since RFC 6901 bounds no
/// pointer and RFC 3986 no fragment:
///
/// | Option | Admits | Where it is not set | Upper bound, text | Upper bound, fragment |
/// |---|---|---|---|---|
/// | `min_length` | a text of at least this length | 0 | 8,192 | 65,536 |
/// | `max_length` | a text of at most this length | 1,024, or 8,192 for a fragment | 8,192 | 65,536 |
///
/// A read refuses a text of a length the options refuse for that, whatever else is wrong with it,
/// as a [`JsonPointerParserError::Length`] with no index. A write is held to the same bounds, by
/// the length of the text it would append.
///
/// A format is `Copy`, `Send` and `Sync`, holds nothing of what it read, and has `const`
/// construction, so a `static` holds one. Two formats are equal where their options are, as the
/// accessors answer them. Its fields are private, so that a program makes one only through the
/// builder, which refuses options that admit nothing:
///
/// ```compile_fail,E0451
/// use ltr8_jsonpointer::{Form, JsonPointerFormat};
/// let _ = JsonPointerFormat { form: Form::Text, min_length: 9, max_length: 1 };
/// ```
///
/// ```
/// use ltr8_jsonpointer::{Form, JsonPointer, JsonPointerFormat};
///
/// let pointer: JsonPointer = JsonPointerFormat::STANDARD.read("/a~1b/0")?;
/// let mut fragment = String::new();
/// JsonPointerFormat::FRAGMENT.write(&mut fragment, &pointer)?;
/// assert_eq!(fragment, "/a~1b/0");
///
/// // A pointer of 4,096 code points at most, past the default of 1,024.
/// let wide = JsonPointerFormat::builder().max_length(4096).build()?;
/// assert!(wide.is_valid(&format!("/{}", "a".repeat(2000))));
/// # Ok::<(), Box<dyn core::error::Error>>(())
/// ```
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct JsonPointerFormat {
    form: Form,
    min_length: u64,
    max_length: u64,
}

/// The options of a [`JsonPointerFormat`], set one at a time. A setter that is called twice keeps
/// the second.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
#[must_use]
pub struct JsonPointerFormatBuilder {
    form: Form,
    min_length: Option<u64>,
    max_length: Option<u64>,
}

/// Why a text is refused, before the error is made: the error's count is made only for `read`.
#[derive(Debug, Clone, Copy)]
enum Fault {
    Short,
    Long,
    Syntax(Reason, usize),
}

impl JsonPointerFormat {
    /// The format of a pointer's text and no other option: at most 1,024 code points.
    pub const STANDARD: Self = Self {
        form: Form::Text,
        min_length: 0,
        max_length: TEXT_MAX,
    };

    /// The format of a URI fragment identifier and no other option: at most 8,192 code points.
    pub const FRAGMENT: Self = Self {
        form: Form::Fragment,
        min_length: 0,
        max_length: FRAGMENT_MAX,
    };

    /// Begins a format whose options are set one at a time, of a pointer's text unless
    /// [`form`](JsonPointerFormatBuilder::form) says otherwise.
    pub const fn builder() -> JsonPointerFormatBuilder {
        JsonPointerFormatBuilder {
            form: Form::Text,
            min_length: None,
            max_length: None,
        }
    }

    /// The text the format reads and writes.
    #[must_use]
    pub const fn form(&self) -> Form {
        self.form
    }

    /// The least length of a text, in code points: 0 where none was given.
    #[must_use]
    pub const fn min_length(&self) -> u64 {
        self.min_length
    }

    /// The greatest length of a text, in code points: the one given, or 1,024 for a pointer's text
    /// and 8,192 for a fragment.
    #[must_use]
    pub const fn max_length(&self) -> u64 {
        self.max_length
    }

    /// Reads the text to a pointer.
    ///
    /// A text is anything that gives its bytes: a `str`, or octets that may be no UTF-8, which are
    /// refused for [`Reason::Encoding`] where they are not. A range of a larger text is read from a
    /// slice of it, with no copy, and an index counts from the slice's start.
    ///
    /// # Errors
    ///
    /// The text is of a length that the options refuse, or it is not of the format's form. The
    /// length is judged first, and then the layers in this order, the first fault of the lowest
    /// being the one given: the grammar of a fragment, the encoding, the pointer.
    pub fn read<T: AsRef<[u8]> + ?Sized>(
        &self,
        text: &T,
    ) -> Result<JsonPointer, JsonPointerParserError> {
        let text = text.as_ref();
        self.judge(text)
            .map_err(|fault| self.refusal(text, fault))?;
        self.pointer(text)
            .map_err(|fault| self.refusal(text, fault))
    }

    /// The pointer that [`read`](Self::read) answers, or `None` where it refuses. It makes no
    /// error.
    #[must_use]
    pub fn try_read<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> Option<JsonPointer> {
        let text = text.as_ref();
        self.judge(text).ok()?;
        self.pointer(text).ok()
    }

    /// Reads the text and answers it as it was given, borrowed: a text that [`read`](Self::read)
    /// reads, judged by every option as `read` judges it, and refused where `read` refuses it, with
    /// the same error. A fragment is answered as written, its percent-encodings kept.
    ///
    /// # Errors
    ///
    /// Those of [`read`](Self::read).
    pub fn read_str<'t, T: AsRef<[u8]> + ?Sized>(
        &self,
        text: &'t T,
    ) -> Result<&'t str, JsonPointerParserError> {
        let text = text.as_ref();
        self.judge(text)
            .map_err(|fault| self.refusal(text, fault))?;
        judged_str(text).map_err(|fault| self.refusal(text, fault))
    }

    /// The text that [`read_str`](Self::read_str) answers, or `None` where it refuses. It makes no
    /// error.
    #[must_use]
    pub fn try_read_str<'t, T: AsRef<[u8]> + ?Sized>(&self, text: &'t T) -> Option<&'t str> {
        let text = text.as_ref();
        self.judge(text).ok()?;
        judged_str(text).ok()
    }

    /// Reads the text and folds the caller's function over its tokens, with no pointer made: from
    /// `start`, the function is handed what it answered last and each token, decoded, in order. It
    /// is called once a token, only after the whole text is judged, and never for a text refused;
    /// the empty pointer, which has no token, answers `start`.
    ///
    /// A token is borrowed from the text where it holds no escape, and from one buffer the read
    /// reuses where it does, which grows at most once a token: in a fragment, an escape is a `~` or
    /// a `%`.
    ///
    /// ```
    /// use ltr8_jsonpointer::JsonPointerFormat;
    ///
    /// let text = "/a%2Fb/m~0n";
    /// let tokens = JsonPointerFormat::FRAGMENT.read_value(text, Vec::new(), |mut all, token| {
    ///     all.push(token.to_owned());
    ///     all
    /// })?;
    /// assert_eq!(tokens, ["a", "b", "m~n"]);
    /// # Ok::<(), ltr8_jsonpointer::JsonPointerParserError>(())
    /// ```
    ///
    /// # Errors
    ///
    /// Those of [`read`](Self::read).
    pub fn read_value<A, T, F>(
        &self,
        text: &T,
        start: A,
        token: F,
    ) -> Result<A, JsonPointerParserError>
    where
        T: AsRef<[u8]> + ?Sized,
        F: FnMut(A, &str) -> A,
    {
        let text = text.as_ref();
        self.judge(text)
            .map_err(|fault| self.refusal(text, fault))?;
        self.fold(text, start, token)
            .map_err(|fault| self.refusal(text, fault))
    }

    /// What [`read_value`](Self::read_value) answers, or `None` where it refuses. It makes no
    /// error, and calls the function only for a text it reads.
    pub fn try_read_value<A, T, F>(&self, text: &T, start: A, token: F) -> Option<A>
    where
        T: AsRef<[u8]> + ?Sized,
        F: FnMut(A, &str) -> A,
    {
        let text = text.as_ref();
        self.judge(text).ok()?;
        self.fold(text, start, token).ok()
    }

    /// Whether [`read`](Self::read) reads the text. It makes no pointer and no error, and
    /// allocates nothing.
    #[must_use]
    pub fn is_valid<T: AsRef<[u8]> + ?Sized>(&self, text: &T) -> bool {
        self.judge(text.as_ref()).is_ok()
    }

    /// Appends the pointer in the format's form: its text, or the fragment with the fewest
    /// percent-encodings, in upper-case digits. The format's [`read`](Self::read) of what it
    /// appends answers an equal pointer.
    ///
    /// # Errors
    ///
    /// The text it would append is of a length the options refuse, a
    /// [`JsonPointerParserError::Length`]. Nothing is appended.
    pub fn write<S: Sink>(
        &self,
        sink: &mut S,
        pointer: &JsonPointer,
    ) -> Result<(), JsonPointerParserError> {
        let text = pointer.as_str();
        self.held(|most| self.spelled(text, most))?;
        match self.form {
            Form::Text => sink.append(text),
            Form::Fragment => append_fragment(sink, text),
        }
        Ok(())
    }

    /// Appends the pointer of these tokens, each written with `~` as `~0` and `/` as `~1`, in the
    /// format's form, as [`write`](Self::write) writes the pointer
    /// [`JsonPointer::from_tokens`] makes of them. The format's [`read_value`](Self::read_value) of
    /// what it appends is handed the same tokens.
    ///
    /// # Errors
    ///
    /// Those of [`write`](Self::write).
    pub fn write_parts<S: Sink, P: AsRef<str>>(
        &self,
        sink: &mut S,
        tokens: &[P],
    ) -> Result<(), JsonPointerParserError> {
        self.held(|most| self.spelled_tokens(tokens, most))?;
        for token in tokens {
            append_token(sink, self.form, token.as_ref());
        }
        Ok(())
    }

    /// Appends the text as it is, where [`read_str`](Self::read_str) reads it, so that a text read
    /// and written goes both ways unchanged under every option.
    ///
    /// # Errors
    ///
    /// Those of [`read`](Self::read) of the text, its index into the text given. Nothing is
    /// appended.
    pub fn write_str<S: Sink>(
        &self,
        sink: &mut S,
        text: &str,
    ) -> Result<(), JsonPointerParserError> {
        let octets = text.as_bytes();
        self.judge(octets)
            .map_err(|fault| self.refusal(octets, fault))?;
        sink.append(text);
        Ok(())
    }

    /// Whether [`write`](Self::write) writes the pointer. It spells nothing, allocates nothing,
    /// and counts no further than the first character that takes it past `max_length`.
    #[must_use]
    pub fn is_writable(&self, pointer: &JsonPointer) -> bool {
        self.within(self.spelled(pointer.as_str(), self.max_length))
    }

    /// Whether [`write_parts`](Self::write_parts) writes the tokens. It spells nothing, allocates
    /// nothing, and counts no further than the first character that takes it past `max_length`.
    #[must_use]
    pub fn is_writable_parts<P: AsRef<str>>(&self, tokens: &[P]) -> bool {
        self.within(self.spelled_tokens(tokens, self.max_length))
    }

    /// Whether [`write_str`](Self::write_str) writes the text, which is where
    /// [`is_valid`](Self::is_valid) is true.
    #[must_use]
    pub fn is_writable_str(&self, text: &str) -> bool {
        self.is_valid(text)
    }

    const fn kind(&self) -> Kind {
        match self.form {
            Form::Text => Kind::Pointer,
            Form::Fragment => Kind::Fragment,
        }
    }

    /// Judges the length and then the text. The length is judged first, `min_length` before
    /// `max_length`; ltr8-unicode-units counts no more of the text than the answer needs, and
    /// nothing where its size in octets settles it.
    fn judge(&self, text: &[u8]) -> Result<(), Fault> {
        if self.min_length > 0 && is_shorter_than_code_points_bytes(text, figure(self.min_length)) {
            return Err(Fault::Short);
        }
        if is_longer_than_code_points_bytes(text, figure(self.max_length)) {
            return Err(Fault::Long);
        }
        read::check(self.kind(), text).map_err(|(reason, index)| Fault::Syntax(reason, index))
    }

    /// The error of a text refused, its count made here and only here.
    fn refusal(&self, text: &[u8], fault: Fault) -> JsonPointerParserError {
        let count = || u64::try_from(code_point_length(text)).unwrap_or(u64::MAX);
        match fault {
            Fault::Short => JsonPointerParserError::Length {
                constraint: Constraint::MinLength,
                count: count(),
                bound: self.min_length,
            },
            Fault::Long => JsonPointerParserError::Length {
                constraint: Constraint::MaxLength,
                count: count(),
                bound: self.max_length,
            },
            Fault::Syntax(reason, index) => JsonPointerParserError::Syntax { reason, index },
        }
    }

    /// The pointer of a judged text.
    fn pointer(&self, text: &[u8]) -> Result<JsonPointer, Fault> {
        read::text(self.kind(), text)
            .map(JsonPointer::from_judged)
            .map_err(|(reason, index)| Fault::Syntax(reason, index))
    }

    /// Folds the function over the tokens of a judged text.
    fn fold<A, F>(&self, text: &[u8], start: A, token: F) -> Result<A, Fault>
    where
        F: FnMut(A, &str) -> A,
    {
        match self.form {
            // A pointer's text that was judged is UTF-8.
            Form::Text => Ok(fold_tokens(judged_str(text)?, start, token)),
            Form::Fragment => fold_fragment(text, start, token),
        }
    }

    /// The length in code points of the text a write of a pointer of this text appends, counted no
    /// further than past `most`: a write that the length refuses is refused without its whole
    /// text read, and only its error counts it all.
    fn spelled(&self, text: &str, most: u64) -> u64 {
        // Summed in `u64`, since a fragment's text is up to three times its octets, which a
        // `usize` of 32 bits cannot always hold.
        let mut length: u64 = 0;
        match self.form {
            Form::Text => {
                for _ in text.chars() {
                    length = length.saturating_add(1);
                    if length > most {
                        break;
                    }
                }
            }
            Form::Fragment => {
                for octet in text.bytes() {
                    length = length.saturating_add(fragment_width(octet));
                    if length > most {
                        break;
                    }
                }
            }
        }
        length
    }

    /// The length in code points of the text a write of these tokens appends, counted no further
    /// than past `most`, as `spelled` counts.
    fn spelled_tokens<P: AsRef<str>>(&self, tokens: &[P], most: u64) -> u64 {
        let mut length: u64 = 0;
        for token in tokens {
            length = length.saturating_add(1);
            for c in token.as_ref().chars() {
                if length > most {
                    return length;
                }
                length = length.saturating_add(match (c, self.form) {
                    ('~' | '/', _) => 2,
                    (_, Form::Text) => 1,
                    (c, Form::Fragment) => {
                        let mut octets = [0; 4];
                        c.encode_utf8(&mut octets).bytes().map(fragment_width).sum()
                    }
                });
            }
            if length > most {
                return length;
            }
        }
        length
    }

    /// Whether a length counted no further than past `max_length` is within the bounds.
    fn within(&self, length: u64) -> bool {
        self.min_length <= length && length <= self.max_length
    }

    /// Holds the length of what a write would append to the bounds, `min_length` first. `spell`
    /// counts it no further than past the figure it is given; a length past `max_length` is
    /// counted again in full, only for the error.
    fn held(&self, spell: impl Fn(u64) -> u64) -> Result<(), JsonPointerParserError> {
        let length = spell(self.max_length);
        let (constraint, count, bound) = if length < self.min_length {
            (Constraint::MinLength, length, self.min_length)
        } else if length > self.max_length {
            (Constraint::MaxLength, spell(u64::MAX), self.max_length)
        } else {
            return Ok(());
        };
        Err(JsonPointerParserError::Length {
            constraint,
            count,
            bound,
        })
    }
}

impl Default for JsonPointerFormat {
    /// [`JsonPointerFormat::STANDARD`].
    fn default() -> Self {
        Self::STANDARD
    }
}

impl JsonPointerFormatBuilder {
    /// Reads and writes this form: a pointer's text, which is where it is not set, or a fragment.
    pub const fn form(mut self, form: Form) -> Self {
        self.form = form;
        self
    }

    /// Admits a text of at least this many code points.
    pub const fn min_length(mut self, code_points: u64) -> Self {
        self.min_length = Some(code_points);
        self
    }

    /// Admits a text of at most this many code points.
    pub const fn max_length(mut self, code_points: u64) -> Self {
        self.max_length = Some(code_points);
        self
    }

    /// Makes the format.
    ///
    /// # Errors
    ///
    /// Options make no format in two cases: a `max_length` above 8,192 for a pointer's text and
    /// 65,536 for a fragment, which is not allowed, and a `min_length` above the `max_length` set
    /// or by default, which admits nothing. The error says which, and names the first it finds.
    pub const fn build(self) -> Result<JsonPointerFormat, BuildError> {
        let (default, above) = match self.form {
            Form::Text => (TEXT_MAX, "max_length is above 8192, the most for a pointer"),
            Form::Fragment => (
                FRAGMENT_MAX,
                "max_length is above 65536, the most for a fragment",
            ),
        };
        let max_length = match self.max_length {
            Some(max) => max,
            None => default,
        };
        if max_length > UPPER * default {
            return Err(BuildError(above));
        }
        let min_length = match self.min_length {
            Some(min) => min,
            None => 0,
        };
        if min_length > max_length {
            return Err(BuildError("min_length is above max_length"));
        }
        Ok(JsonPointerFormat {
            form: self.form,
            min_length,
            max_length,
        })
    }
}

/// A figure of the options as a count of code points to judge by. Every figure a format holds is
/// at most 65,536, which every `usize` holds.
fn figure(figure: u64) -> usize {
    usize::try_from(figure).unwrap_or(usize::MAX)
}

/// The judged text as a `str`. A judged text is UTF-8, so the fault is not reached.
fn judged_str(text: &[u8]) -> Result<&str, Fault> {
    str::from_utf8(text).map_err(|error| Fault::Syntax(Reason::Encoding, error.valid_up_to()))
}

/// How many characters of a fragment write this octet of a pointer's text: 1 where the grammar of a
/// fragment admits it as itself, 3 where it is `%` and two digits.
fn fragment_width(octet: u8) -> u64 {
    if is_fragment_character(octet) { 1 } else { 3 }
}

/// Appends a pointer's text as a fragment, each octet that the grammar admits as itself and every
/// other as `%` and two upper-case digits.
pub(crate) fn append_fragment<S: Append + ?Sized>(sink: &mut S, text: &str) {
    sink.reserve_bytes(text.len());
    for &octet in text.as_bytes() {
        append_fragment_octet(sink, octet);
    }
}

fn append_fragment_octet<S: Append + ?Sized>(sink: &mut S, octet: u8) {
    const DIGITS: &[u8; 16] = b"0123456789ABCDEF";
    if is_fragment_character(octet) {
        sink.append_ascii(octet);
    } else {
        sink.append_ascii(b'%');
        sink.append_ascii(DIGITS[usize::from(octet >> 4)]);
        sink.append_ascii(DIGITS[usize::from(octet & 15)]);
    }
}

/// Appends a `/` and the token, escaped, in the form.
pub(crate) fn append_token<S: Append + ?Sized>(sink: &mut S, form: Form, token: &str) {
    sink.reserve_bytes(1 + token.len());
    sink.append_ascii(b'/');
    for c in token.chars() {
        match c {
            '~' => sink.append("~0"),
            '/' => sink.append("~1"),
            other => {
                let mut octets = [0; 4];
                let other = other.encode_utf8(&mut octets);
                match form {
                    Form::Text => sink.append(other),
                    Form::Fragment => {
                        for &octet in other.as_bytes() {
                            append_fragment_octet(sink, octet);
                        }
                    }
                }
            }
        }
    }
}

/// Folds the function over the tokens of a judged pointer's text, each decoded.
fn fold_tokens<A, F>(text: &str, start: A, mut token: F) -> A
where
    F: FnMut(A, &str) -> A,
{
    let mut folded = start;
    let Some(mut rest) = text.strip_prefix('/') else {
        return folded;
    };
    let mut decoded = String::new();
    loop {
        let end = rest.find('/').unwrap_or(rest.len());
        let raw = &rest[..end];
        folded = if raw.contains('~') {
            decoded.clear();
            // The decoded token is no longer than the token as written, so the buffer grows at
            // most once a token.
            decoded.reserve(raw.len());
            unescape_into(raw, &mut decoded);
            token(folded, &decoded)
        } else {
            token(folded, raw)
        };
        match rest.get(end + 1..) {
            Some(after) => rest = after,
            None => return folded,
        }
    }
}

/// Folds the function over the tokens of a judged fragment, each decoded. A token is found in the
/// fragment as written, between two octets of `/`, each written as itself or as `%2F`, and is
/// borrowed from it where it holds no `%` and no `~`; one that does is decoded into one buffer,
/// which every token reuses and which grows at most once a token. No `String` of the whole
/// pointer is made.
fn fold_fragment<A, F>(text: &[u8], start: A, mut token: F) -> Result<A, Fault>
where
    F: FnMut(A, &str) -> A,
{
    let mut folded = start;
    // A judged fragment that is not empty begins with a `/`, as itself or as `%2F`.
    let Some(&first) = text.first() else {
        return Ok(folded);
    };
    let mut from = if first == b'%' { 3 } else { 1 };
    let ends = read::octets(Kind::Fragment, text)
        .skip(1)
        .filter(|&(octet, _)| octet == b'/')
        .map(|(_, at)| at)
        .chain(core::iter::once(text.len()));
    let mut decoded: Vec<u8> = Vec::new();
    for end in ends {
        let written = text.get(from..end).unwrap_or_default();
        let octets = if written.iter().any(|&byte| byte == b'%' || byte == b'~') {
            decoded.clear();
            // The decoded token is no longer than the token as written, so the buffer grows at
            // most once a token.
            decoded.reserve(written.len());
            unescape_fragment_into(written, &mut decoded);
            decoded.as_slice()
        } else {
            written
        };
        // A judged fragment's octets are UTF-8, so the fault is not reached.
        let decoded_token =
            str::from_utf8(octets).map_err(|_| Fault::Syntax(Reason::Encoding, from))?;
        folded = token(folded, decoded_token);
        from = end + if text.get(end) == Some(&b'%') { 3 } else { 1 };
    }
    Ok(folded)
}

/// Decodes a token of a judged fragment as written: each `%` and two digits is its octet, and of
/// those octets `~0` is `~` and `~1` is `/`, read from the left.
fn unescape_fragment_into(written: &[u8], decoded: &mut Vec<u8>) {
    let mut octets = read::octets(Kind::Fragment, written).map(|(octet, _)| octet);
    while let Some(octet) = octets.next() {
        decoded.push(match octet {
            // A tilde of a judged pointer is followed by 0 or 1.
            b'~' if octets.next() == Some(b'0') => b'~',
            b'~' => b'/',
            other => other,
        });
    }
}

/// Decodes a judged token: `~0` is `~` and `~1` is `/`, read from the left.
pub(crate) fn unescape_into(token: &str, decoded: &mut String) {
    let mut rest = token;
    while let Some(at) = rest.find('~') {
        decoded.push_str(&rest[..at]);
        let after = &rest[at + 1..];
        // A tilde of a judged pointer is followed by 0 or 1, which are one byte each.
        decoded.push(if after.starts_with('0') { '~' } else { '/' });
        rest = after.get(1..).unwrap_or("");
    }
    decoded.push_str(rest);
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
        let text = JsonPointerFormat::builder().min_length(3).max_length(10);
        let text = text.build().unwrap();
        let fragment = JsonPointerFormat::builder().form(Form::Fragment).build();
        let fragment = fragment.unwrap();
        let standard = JsonPointerFormat::STANDARD;
        let wide = |character: &str, count: usize| character.repeat(count).into_bytes();
        let short = Some(Constraint::MinLength);
        let long = Some(Constraint::MaxLength);
        let table: [(JsonPointerFormat, Vec<u8>, Option<Constraint>); 12] = [
            (text, b"ab".to_vec(), short),
            (text, wide("\u{1F600}", 2), short),
            (text, b"abc".to_vec(), None),
            (text, wide("\u{1F600}", 3), None),
            (text, wide("\u{1F600}", 10), None),
            (text, wide("\u{1F600}", 11), long),
            (text, [0xE2, 0x82].repeat(10), None),
            (text, [0xE2, 0x82].repeat(11), long),
            (text, vec![0x80; 11], long),
            (standard, wide("\u{20AC}", 1024), None),
            (standard, wide("\u{20AC}", 1025), long),
            (fragment, vec![b'a'; 8193], long),
        ];
        for (format, text, expected) in table {
            let judged = match format.judge(&text) {
                Err(Fault::Short) => Some(Constraint::MinLength),
                Err(Fault::Long) => Some(Constraint::MaxLength),
                _ => None,
            };
            assert_eq!(judged, expected, "{} octets", text.len());
        }
    }

    /// A write counts what it would append as a read of it counts it.
    #[test]
    fn a_write_counts_what_a_read_of_it_counts() {
        let tokens = ["", "a~/b", "\u{e9}\u{1F600}", "%#", " "];
        for format in [JsonPointerFormat::STANDARD, JsonPointerFormat::FRAGMENT] {
            let mut written = String::new();
            format.write_parts(&mut written, &tokens).unwrap();
            let count = u64::try_from(written.chars().count()).unwrap();
            assert_eq!(format.spelled_tokens(&tokens, u64::MAX), count, "{written}");
            let pointer = JsonPointer::from_tokens(tokens);
            assert_eq!(
                format.spelled(pointer.as_str(), u64::MAX),
                count,
                "{written}"
            );
        }
    }

    /// A write's length is counted no further than the first figure past `most`, within a token
    /// and between tokens, empty ones among them, so a check reads no more of a long value than
    /// its bound needs; the figure is exact up to `most`.
    #[test]
    fn a_length_is_counted_no_further_than_past_its_most() {
        let long = "a".repeat(5_000);
        let wide = "\u{e9}".repeat(5_000);
        let empty = vec![""; 5_000];
        for form in [Form::Text, Form::Fragment] {
            let format = JsonPointerFormat::builder().form(form).build().unwrap();
            assert_eq!(format.spelled(&alloc::format!("/{long}"), 10), 11);
            assert_eq!(format.spelled_tokens(&[&long], 10), 11);
            assert_eq!(format.spelled_tokens(&empty, 10), 11);
            assert_eq!(format.spelled(&"/".repeat(5_000), 10), 11);
            assert_eq!(format.spelled(&alloc::format!("/{long}"), 5_001), 5_001);
            assert_eq!(format.spelled_tokens(&empty, 5_000), 5_000);
        }
        // A character of a fragment's text counts as its encoding: `%C3%A9` is six.
        assert_eq!(
            JsonPointerFormat::FRAGMENT.spelled(&alloc::format!("/{wide}"), 10),
            13
        );
        assert_eq!(JsonPointerFormat::FRAGMENT.spelled_tokens(&[&wide], 10), 13);
        assert_eq!(JsonPointerFormat::STANDARD.spelled_tokens(&[&wide], 10), 11);
    }
}
