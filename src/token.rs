/// The greatest value of an array index that is answered, 2^53 - 1, which every port holds exactly.
const GREATEST: u64 = (1 << 53) - 1;

/// Whether a token is an array index, the `array-index` of section 4 of RFC 6901: `0`, or ASCII
/// digits that `0` does not lead. It has no greatest value here, so a token of a thousand digits
/// is one.
///
/// A token is a decoded reference token, as [`JsonPointer::tokens`](crate::JsonPointer::tokens)
/// gives it, and `~0` is the two characters `~` and `0`.
#[must_use]
pub fn is_array_index(token: &str) -> bool {
    match token.as_bytes().split_first() {
        Some((b'0', rest)) => rest.is_empty(),
        Some((b'1'..=b'9', rest)) => rest.iter().all(u8::is_ascii_digit),
        _ => false,
    }
}

/// The value of a token that is an array index, from 0 to 2^53 - 1, which is 9,007,199,254,740,991.
/// A token that is no array index has none, and neither has an index that is greater.
#[must_use]
pub fn array_index(token: &str) -> Option<u64> {
    if !is_array_index(token) {
        return None;
    }
    let mut value: u64 = 0;
    for digit in token.bytes() {
        // The value is at most 2^53 - 1 before each digit, so the sum is far below 2^64.
        value = value * 10 + u64::from(digit - b'0');
        if value > GREATEST {
            return None;
        }
    }
    Some(value)
}

/// Whether a token is exactly `-`, section 4's element after the last of an array.
#[must_use]
pub fn is_after_last(token: &str) -> bool {
    token == "-"
}
