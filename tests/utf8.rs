//! The UTF-8 that a pointer and a fragment are read as, against the host's own decoder: every
//! character, and every leading octet with every second octet. Both reads are asked, `is_valid`
//! and `read`, since each judges the octets and a fault in one is not saved by the other.

use ltr8_jsonpointer::{JsonPointer, JsonPointerFormat, JsonPointerParserError, Reason};

/// A fragment of a slash and the octets, each encoded.
fn encoded(octets: &[u8]) -> String {
    let mut text = String::from("/");
    for octet in octets {
        text.push_str(&format!("%{octet:02X}"));
    }
    text
}

/// What both reads answer of the octets after a slash, as a pointer and as a fragment, held to
/// the host: they are read exactly when the host reads them as UTF-8, and refused for `Encoding`
/// at the first octet that the host stops at, and in a fragment at the `%` that writes it.
fn same_as_the_host(octets: &[u8]) {
    let mut pointer_text = b"/".to_vec();
    pointer_text.extend(octets);
    let pointer = pointer_text.clone();
    let fragment = encoded(octets);
    let host = std::str::from_utf8(octets);
    // A tilde is an escape, and no octet of a sequence beyond ASCII is one.
    let (read_pointer, read_fragment) = (
        JsonPointerFormat::STANDARD.read(&pointer),
        JsonPointerFormat::FRAGMENT.read(&fragment),
    );
    assert_eq!(
        JsonPointerFormat::STANDARD.is_valid(&pointer),
        host.is_ok(),
        "{octets:02X?}"
    );
    assert_eq!(
        JsonPointerFormat::FRAGMENT.is_valid(&fragment),
        host.is_ok(),
        "{octets:02X?}"
    );
    match host {
        Ok(text) => {
            let pointer = read_pointer.expect("read");
            assert_eq!(
                pointer.as_str().as_bytes(),
                &pointer_text[..],
                "{octets:02X?}"
            );
            if !text.contains('/') {
                assert_eq!(
                    pointer.tokens().collect::<Vec<_>>(),
                    [text],
                    "{octets:02X?}"
                );
            }
            assert_eq!(read_fragment.expect("read"), pointer, "{octets:02X?}");
        }
        Err(error) => {
            let at = error.valid_up_to();
            let refused = |answer: Result<JsonPointer, JsonPointerParserError>, index| match answer
            {
                Err(JsonPointerParserError::Syntax {
                    reason,
                    index: found,
                    ..
                }) => {
                    assert_eq!((reason, found), (Reason::Encoding, index), "{octets:02X?}");
                }
                other => panic!("{octets:02X?}: {other:?}"),
            };
            refused(read_pointer, 1 + at);
            refused(read_fragment, 1 + 3 * at);
        }
    }
}

/// Every character, alone and after another, as a pointer and as a fragment.
#[test]
fn every_character_and_leading_octet_is_judged_as_the_host_does() {
    let mut buffer = [0u8; 4];
    let mut tried = 0;
    for c in char::MIN..=char::MAX {
        let octets = c.encode_utf8(&mut buffer).as_bytes().to_vec();
        if c == '~' {
            // A tilde that escapes nothing, which is no character's fault.
            assert!(!JsonPointerFormat::STANDARD.is_valid("/~"));
            continue;
        }
        same_as_the_host(&octets);
        let mut two = octets.clone();
        two.extend("\u{e9}".as_bytes());
        same_as_the_host(&two);
        tried += 1;
    }
    // Every scalar value but the tilde: 0x110000 less the 0x800 surrogates, less one.
    assert_eq!(tried, 0x11_0000 - 0x800 - 1);

    // Every leading octet from 0x80, with every second octet, alone and with one and two 0x80
    // after it: the octets that begin no sequence, each range of each leading octet, and a
    // sequence that is cut short, whole, or too long.
    let mut sequences = 0;
    for lead in 0x80..=0xFFu8 {
        for second in 0..=0xFFu8 {
            for tail in [&[][..], &[0x80], &[0x80, 0x80]] {
                let mut octets = vec![lead, second];
                octets.extend(tail);
                same_as_the_host(&octets);
                sequences += 1;
            }
        }
    }
    assert_eq!(sequences, 128 * 256 * 3);
}
