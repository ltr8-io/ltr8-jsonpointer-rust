//! The cases of the hub's family `choice-length-limit` that its suite gained with version 3 of the
//! case format, after the commit `scripts/fetch-references.sh` pins, which `tests/hub` reads at
//! version 2: a write held to the lengths under options and by default, in both forms, its count,
//! and a read's count. `lengths/cases.rs` states them, each with the id it has at the hub.
//!
//! Each is asked here as the contract of version 3 asks it, through every read and write the
//! format has, until the suite's reader reads version 3. Two kinds are left out: a case of a lone
//! surrogate, which no `str` holds (the port declares `lone_surrogates`), and a case the suite
//! already held at the pin, but for the two spellings out of bounds, whose rule version 3 changed.

mod cases;

use cases::CASES;
use ltr8_jsonpointer::{Constraint, Form, JsonPointer, JsonPointerFormat, JsonPointerParserError};

/// A text as runs: each piece and how many times it stands in a row.
type Runs = &'static [(&'static str, usize)];

/// Octets as runs.
type OctetRuns = &'static [(&'static [u8], usize)];

/// What a case gives the format.
enum Asked {
    Text(Runs),
    Octets(OctetRuns),
    Value(&'static [Runs]),
    Options,
}

/// What the case states.
enum Answer {
    /// A value written to this text.
    Written(Runs),
    /// A text read, whose value is written to this text but where a length breaks it.
    Read(Runs),
    /// Refused for a length, with the count.
    Length(Constraint, u64),
    /// No format is made of the options.
    Options,
}

struct Case {
    id: &'static str,
    form: Form,
    min: Option<u64>,
    max: Option<u64>,
    asked: Asked,
    answer: Answer,
}

fn text(runs: Runs) -> String {
    runs.iter()
        .map(|(piece, count)| piece.repeat(*count))
        .collect()
}

fn octets(runs: OctetRuns) -> Vec<u8> {
    runs.iter()
        .flat_map(|(piece, count)| piece.repeat(*count))
        .collect()
}

/// The format of the options, by the builder, each set only where the case sets it.
fn made(form: Form, min: Option<u64>, max: Option<u64>) -> Option<JsonPointerFormat> {
    let mut builder = JsonPointerFormat::builder().form(form);
    if let Some(min) = min {
        builder = builder.min_length(min);
    }
    if let Some(max) = max {
        builder = builder.max_length(max);
    }
    builder.build().ok()
}

/// The greatest `max_length` of a form, its ceiling.
fn ceiling(form: Form) -> u64 {
    if form == Form::Text { 8192 } else { 65536 }
}

/// The refusal for a length that the case states, its bound the format's own.
fn length(
    format: &JsonPointerFormat,
    constraint: Constraint,
    count: u64,
) -> (Constraint, u64, u64) {
    let bound = match constraint {
        Constraint::MinLength => format.min_length(),
        _ => format.max_length(),
    };
    (constraint, count, bound)
}

fn refusal(error: JsonPointerParserError) -> Result<(Constraint, u64, u64), String> {
    match error {
        JsonPointerParserError::Length {
            constraint,
            count,
            bound,
            ..
        } => Ok((constraint, count, bound)),
        other => Err(format!("refused with {other:?}")),
    }
}

/// Every write of the format, of the pointer and of its tokens, each into a `String` and a
/// `Vec<u8>` that hold text before it: each answers alike, and a refused one appends nothing.
fn writes(
    format: &JsonPointerFormat,
    tokens: &[String],
) -> Result<Result<String, (Constraint, u64, u64)>, String> {
    let pointer = JsonPointer::from_tokens(tokens);
    let mut answers = Vec::new();
    for by_parts in [false, true] {
        let mut text = String::from("held\u{e9}");
        let mut bytes = b"held\xFF".to_vec();
        let (into_text, into_bytes) = if by_parts {
            (
                format.write_parts(&mut text, tokens),
                format.write_parts(&mut bytes, tokens),
            )
        } else {
            (
                format.write(&mut text, &pointer),
                format.write(&mut bytes, &pointer),
            )
        };
        for (answer, appended) in [
            (
                into_text,
                text.strip_prefix("held\u{e9}").map(str::to_owned),
            ),
            (
                into_bytes,
                bytes
                    .strip_prefix(b"held\xFF")
                    .and_then(|after| String::from_utf8(after.to_vec()).ok()),
            ),
        ] {
            let appended =
                appended.ok_or("the write changed what the sink held, or is no UTF-8")?;
            answers.push(match answer {
                Ok(()) => Ok(appended),
                Err(error) if appended.is_empty() => Err(refusal(error)?),
                Err(_) => return Err("a refused write appended".into()),
            });
        }
    }
    let checks = [
        format.is_writable(&pointer),
        format.is_writable_parts(tokens),
    ];
    let first = answers.remove(0);
    if answers.iter().any(|answer| *answer != first) {
        return Err(format!("the writes part: {first:?} {answers:?}"));
    }
    if checks != [first.is_ok(); 2] {
        return Err(format!("the checks answer {checks:?} of {first:?}"));
    }
    Ok(first)
}

/// Every read of the format, which each refuse the text alike; and, of a text, its write as given.
fn refused_reads(
    format: &JsonPointerFormat,
    given: &[u8],
) -> Result<(Constraint, u64, u64), String> {
    let error = format.read(given).err().ok_or("the read accepts")?;
    let mut larger = b"/~".to_vec();
    larger.extend(given);
    larger.extend(b"~%");
    let slice = &larger[2..2 + given.len()];
    let agree = format.read(slice).err() == Some(error)
        && format.read_str(given).err() == Some(error)
        && format.read_value(given, (), |(), _| ()).err() == Some(error)
        && format.try_read(given).is_none()
        && format.try_read_str(given).is_none()
        && format.try_read_value(given, (), |(), _| ()).is_none()
        && !format.is_valid(given);
    if !agree {
        return Err("the reads part".into());
    }
    if let Ok(given) = std::str::from_utf8(given) {
        let mut text = String::from("held");
        let mut bytes = b"held".to_vec();
        if format.write_str(&mut text, given) != Err(error)
            || format.write_str(&mut bytes, given) != Err(error)
            || text != "held"
            || bytes != b"held"
            || format.is_writable_str(given)
        {
            return Err("the write of the text as given is not refused as the read".into());
        }
    }
    refusal(error)
}

fn ask(case: &Case) -> Result<(), String> {
    let Some(format) = made(case.form, case.min, case.max) else {
        return match case.answer {
            Answer::Options => Ok(()),
            _ => Err("the options are refused".into()),
        };
    };
    match (&case.asked, &case.answer) {
        (Asked::Options, _) | (_, Answer::Options) => Err("the options make a format".into()),
        (Asked::Value(tokens), answer) => {
            let tokens: Vec<String> = tokens.iter().map(|runs| text(runs)).collect();
            let wrote = writes(&format, &tokens)?;
            match (answer, wrote) {
                (Answer::Written(written), Ok(wrote)) => {
                    let written = text(written);
                    if wrote != written {
                        return Err(format!("wrote {} code points", wrote.chars().count()));
                    }
                    // The same format reads what it wrote back to the same tokens.
                    let back = format.read(&written).map_err(|e| format!("{e:?}"))?;
                    if back.tokens().collect::<Vec<_>>() != tokens {
                        return Err("the text written reads back to other tokens".into());
                    }
                    Ok(())
                }
                (Answer::Length(constraint, count), Err(refused)) => {
                    let wanted = length(&format, *constraint, *count);
                    if refused == wanted {
                        Ok(())
                    } else {
                        Err(format!("refused {refused:?}, wanted {wanted:?}"))
                    }
                }
                (_, wrote) => Err(format!("the write answered {wrote:?}")),
            }
        }
        (Asked::Text(_) | Asked::Octets(_), Answer::Length(constraint, count)) => {
            let given = match &case.asked {
                Asked::Text(runs) => text(runs).into_bytes(),
                Asked::Octets(runs) => octets(runs),
                _ => unreachable!(),
            };
            let refused = refused_reads(&format, &given)?;
            let wanted = length(&format, *constraint, *count);
            if refused == wanted {
                Ok(())
            } else {
                Err(format!("refused {refused:?}, wanted {wanted:?}"))
            }
        }
        (Asked::Text(input), Answer::Read(written)) => {
            // A spelling out of bounds: the text is read, and the write of its value is refused
            // for the bound that `written` breaks, with `written`'s code points as its count.
            let (input, written) = (text(input), text(written));
            let pointer = format.read(&input).map_err(|e| format!("{e:?}"))?;
            let tokens: Vec<String> = pointer.tokens().map(|t| t.into_owned()).collect();
            let count = written.chars().count() as u64;
            let wanted = if count < format.min_length() {
                Err(length(&format, Constraint::MinLength, count))
            } else if count > format.max_length() {
                Err(length(&format, Constraint::MaxLength, count))
            } else {
                Ok(written.clone())
            };
            let wrote = writes(&format, &tokens)?;
            if wrote != wanted {
                return Err(format!("the write answered {wrote:?}, wanted {wanted:?}"));
            }
            // The format with the bound `written` breaks lifted writes it, and reads it back.
            let lifted = made(case.form, None, Some(ceiling(case.form))).ok_or("no format")?;
            if writes(&lifted, &tokens)? != Ok(written.clone()) {
                return Err("the format with its bound lifted writes another text".into());
            }
            if lifted.read(&written).as_ref() != Ok(&pointer) {
                return Err("the text written reads back to another pointer".into());
            }
            Ok(())
        }
        _ => Err("asks what the contract does not".into()),
    }
}

/// Every case stated, asked as version 3 asks it.
#[test]
fn the_cases_of_choice_length_limit_that_version_3_added_are_answered() {
    // 116 values, 59 texts and 28 octets; 61 written, 140 refused for a length, and 2 read
    // whose writes are refused for the bound their spelling breaks.
    let count = |kind: fn(&Case) -> bool| CASES.iter().filter(|case| kind(case)).count();
    assert_eq!(
        [
            count(|case| matches!(case.asked, Asked::Value(_))),
            count(|case| matches!(case.asked, Asked::Text(_))),
            count(|case| matches!(case.asked, Asked::Octets(_))),
            count(|case| matches!(case.answer, Answer::Written(_))),
            count(|case| matches!(case.answer, Answer::Length(..))),
            count(|case| matches!(case.answer, Answer::Read(_))),
        ],
        [116, 59, 28, 61, 140, 2]
    );
    let failures: Vec<String> = CASES
        .iter()
        .filter_map(|case| ask(case).err().map(|why| format!("{}: {why}", case.id)))
        .collect();
    assert!(failures.is_empty(), "{failures:#?}");
}

/// The table asks what it says it asks: a planted wrong answer of each kind fails.
#[test]
fn a_wrong_answer_in_the_table_fails() {
    let case = |form, min, max, asked, answer| Case {
        id: "planted",
        form,
        min,
        max,
        asked,
        answer,
    };
    let right = [
        case(
            Form::Text,
            Some(3),
            None,
            Asked::Value(&[&[("\u{1F600}", 1)]]),
            Answer::Length(Constraint::MinLength, 2),
        ),
        case(
            Form::Fragment,
            Some(3),
            None,
            Asked::Value(&[&[("\u{1F600}", 1)]]),
            Answer::Written(&[("/%F0%9F%98%80", 1)]),
        ),
        case(
            Form::Text,
            None,
            Some(2),
            Asked::Text(&[("/ab", 1)]),
            Answer::Length(Constraint::MaxLength, 3),
        ),
        case(
            Form::Fragment,
            None,
            Some(2),
            Asked::Octets(&[(b"/\xE2\x82\xFF", 1)]),
            Answer::Length(Constraint::MaxLength, 3),
        ),
        case(
            Form::Fragment,
            Some(13),
            None,
            Asked::Text(&[("/%41%41%C3%A9", 1)]),
            Answer::Read(&[("/AA%C3%A9", 1)]),
        ),
        case(
            Form::Text,
            Some(9000),
            None,
            Asked::Options,
            Answer::Options,
        ),
    ];
    for case in &right {
        assert_eq!(ask(case), Ok(()));
    }
    let wrong = [
        // The count, the constraint, the text written, the verdict and the options.
        case(
            Form::Text,
            Some(3),
            None,
            Asked::Value(&[&[("\u{1F600}", 1)]]),
            Answer::Length(Constraint::MinLength, 5),
        ),
        case(
            Form::Text,
            Some(3),
            None,
            Asked::Value(&[&[("\u{1F600}", 1)]]),
            Answer::Length(Constraint::MaxLength, 2),
        ),
        case(
            Form::Fragment,
            Some(3),
            None,
            Asked::Value(&[&[("\u{1F600}", 1)]]),
            Answer::Written(&[("/%f0%9f%98%80", 1)]),
        ),
        case(
            Form::Fragment,
            Some(3),
            None,
            Asked::Value(&[&[("\u{1F600}", 1)]]),
            Answer::Length(Constraint::MinLength, 13),
        ),
        case(
            Form::Text,
            None,
            Some(2),
            Asked::Text(&[("/ab", 1)]),
            Answer::Length(Constraint::MaxLength, 4),
        ),
        case(
            Form::Fragment,
            None,
            Some(2),
            Asked::Octets(&[(b"/\xE2\x82\xFF", 1)]),
            Answer::Length(Constraint::MaxLength, 4),
        ),
        case(
            Form::Fragment,
            Some(13),
            None,
            Asked::Text(&[("/%41%41%C3%A9", 1)]),
            Answer::Read(&[("/%41A%C3%A9", 1)]),
        ),
        case(
            Form::Text,
            Some(9000),
            None,
            Asked::Value(&[]),
            Answer::Written(&[]),
        ),
        case(Form::Text, Some(3), None, Asked::Options, Answer::Options),
    ];
    for case in &wrong {
        assert!(ask(case).is_err());
    }
}
