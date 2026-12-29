//! Judges a text as a pointer or as a fragment, in the layers that the contract names: the
//! grammar of a fragment, then the encoding, then the pointer. The first fault of the lowest layer
//! that has one is the refusal. Judging allocates nothing, and each layer is one pass over the
//! bytes. ltr8-unicode-units judges the encoding.
//! Making the pointer's text is the one allocation, of the size of the pointer's text
//! and no more, and none for the empty pointer.

use alloc::string::String;
use alloc::vec::Vec;

use ltr8_unicode_units::decode_utf8;

use crate::error::Reason;

/// What a text is read as.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub(crate) enum Kind {
    /// A pointer's text.
    Pointer,
    /// A URI fragment identifier, without the `#`.
    Fragment,
}

/// A fault, and the byte of the text it is at.
pub(crate) type Fault = (Reason, usize);

/// Whether a byte is one that the grammar of a fragment admits as itself, which is the grammar of
/// RFC 3986's `fragment` but for `%`.
pub(crate) fn is_fragment_character(byte: u8) -> bool {
    byte.is_ascii_alphanumeric() || b"-._~!$&'()*+,;=:@/?".contains(&byte)
}

/// Judges the text, which is a whole text and not a part of one: an index is from its start.
pub(crate) fn check(kind: Kind, text: &[u8]) -> Result<(), Fault> {
    if kind == Kind::Fragment {
        grammar(text)?;
    }
    if let Err(at) = well_formed(kind, text) {
        return Err((Reason::Encoding, at));
    }
    let mut octets = octets(kind, text);
    match octets.next() {
        None => return Ok(()),
        Some((b'/', _)) => {}
        Some(_) => return Err((Reason::Start, 0)),
    }
    while let Some((octet, at)) = octets.next() {
        if octet == b'~' && !matches!(octets.next(), Some((b'0' | b'1', _))) {
            return Err((Reason::Escape, at));
        }
    }
    Ok(())
}

/// The octets of a text that has been judged, as a pointer's text in UTF-8.
pub(crate) fn text(kind: Kind, text: &[u8]) -> Result<String, Fault> {
    let octets: Vec<u8> = match kind {
        Kind::Pointer => text.to_vec(),
        Kind::Fragment => {
            // Each `%` of a judged fragment stands for one octet in three bytes, so the size is
            // known before any octet is made, and the vector is allocated once.
            let escapes = text.iter().filter(|&&byte| byte == b'%').count();
            let mut octets = Vec::with_capacity(text.len() - 2 * escapes);
            octets.extend(self::octets(kind, text).map(|(octet, _)| octet));
            octets
        }
    };
    String::from_utf8(octets).map_err(|error| {
        // A text that was judged is UTF-8, so this is not reached. It names the place all the same.
        let at = octets_at(kind, text, error.utf8_error().valid_up_to());
        (Reason::Encoding, at)
    })
}

/// The first fault of the fragment's grammar: a byte it does not admit, or a `%` that does not
/// begin two hexadecimal digits.
fn grammar(text: &[u8]) -> Result<(), Fault> {
    let mut at = 0;
    while let Some(&byte) = text.get(at) {
        if byte == b'%' {
            let digits = text.get(at + 1..at + 3);
            if !digits.is_some_and(|pair| pair.iter().all(u8::is_ascii_hexdigit)) {
                return Err((Reason::Percent, at));
            }
            at += 3;
        } else if is_fragment_character(byte) {
            at += 1;
        } else {
            return Err((Reason::Character, at));
        }
    }
    Ok(())
}

/// The octets that a text stands for, each with the byte of the text where it is written. A
/// fragment is judged by `grammar` before this reads it, so every `%` has two digits.
pub(crate) fn octets(kind: Kind, text: &[u8]) -> impl Iterator<Item = (u8, usize)> + '_ {
    let mut at = 0;
    core::iter::from_fn(move || {
        let start = at;
        let byte = *text.get(start)?;
        if kind == Kind::Fragment && byte == b'%' {
            at += 3;
            let high = digit(*text.get(start + 1)?)?;
            let low = digit(*text.get(start + 2)?)?;
            Some(((high << 4) | low, start))
        } else {
            at += 1;
            Some((byte, start))
        }
    })
}

/// The byte of the text where the octet of this number is written.
fn octets_at(kind: Kind, text: &[u8], number: usize) -> usize {
    octets(kind, text)
        .nth(number)
        .map_or(text.len(), |(_, at)| at)
}

fn digit(byte: u8) -> Option<u8> {
    char::from(byte).to_digit(16).map(|digit| digit as u8)
}

/// Whether the octets that the text stands for are well-formed UTF-8, and where the first sequence
/// that is not begins, as a byte of the text: ltr8-unicode-units judges it.
///
/// A pointer's text is the octets, and is judged whole. A fragment's octets are written where they
/// are, some as `%` and two digits, and are in no slice, so each character's octets, at most four,
/// are gathered into a window on the stack and judged there. Nothing is allocated.
fn well_formed(kind: Kind, text: &[u8]) -> Result<(), usize> {
    if kind == Kind::Pointer {
        return decode_utf8(text)
            .map(|_| ())
            .map_err(|refused| refused.index());
    }
    let mut at = 0;
    while let Some((octet, width)) = octet_at(text, at) {
        if octet.is_ascii() {
            at += width;
            continue;
        }
        let mut window = [0; 4];
        let mut size = 0;
        let mut after = at;
        while size < window.len() {
            let Some((octet, width)) = octet_at(text, after) else {
                break;
            };
            window[size] = octet;
            size += 1;
            after += width;
        }
        // The first character of the window is judged. What follows it may be anything, and is read
        // again from where it begins.
        let first = match decode_utf8(&window[..size]) {
            Ok(_) => size,
            Err(refused) if refused.index() > 0 => refused.index(),
            Err(_) => return Err(at),
        };
        let length = decode_utf8(&window[..first])
            .ok()
            .and_then(|string| string.chars().next())
            .map_or(1, char::len_utf8);
        for _ in 0..length {
            at += octet_at(text, at).map_or(1, |(_, width)| width);
        }
    }
    Ok(())
}

/// The octet that a fragment's text stands for at the byte `at`, and how many bytes write it: 1, or
/// 3 for a `%` and two digits. The text has passed `grammar`. None at its end.
fn octet_at(text: &[u8], at: usize) -> Option<(u8, usize)> {
    let byte = *text.get(at)?;
    if byte == b'%' {
        let high = digit(*text.get(at + 1)?)?;
        let low = digit(*text.get(at + 2)?)?;
        Some(((high << 4) | low, 3))
    } else {
        Some((byte, 1))
    }
}
