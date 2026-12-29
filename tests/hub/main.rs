//! Asks the library every case of the hub's conformance suite but those of a lone surrogate.

mod suite;

use std::collections::BTreeMap;
use std::path::Path;

use ltr8_jsonpointer::{
    Constraint, Form, JsonPointer, JsonPointerFormat, JsonPointerParserError, Reason, array_index,
    is_after_last, is_array_index,
};
use serde_json::{Map, Value, json};
use suite::{Answer, Asked, Case};

/// What a read answers, in the suite's terms. An accepted text gives its tokens.
#[derive(Debug, PartialEq)]
enum Said {
    Accepted(Vec<String>),
    Reason(&'static str, usize),
    Constraint(&'static str),
}

/// How a case's options come out.
enum Made {
    Format(JsonPointerFormat),
    Refused,
    /// An option that a `u64` holds no value for, so that no program can give it.
    Unspeakable,
}

#[derive(Debug)]
enum Asking {
    Asked,
    Unspeakable,
}

/// The families of the suite and the cases of each, as the hub's README states them.
const FAMILIES: [(&str, usize); 19] = [
    ("array-index", 167),
    ("beyond-ascii", 508),
    ("choice-array-index-bound", 16),
    ("choice-fragment-input", 16),
    ("choice-length-limit", 185),
    ("choice-lone-surrogates", 60),
    ("escapes", 156),
    ("first-fault", 176),
    ("fragment-escapes", 156),
    ("fragment-grammar", 282),
    ("fragment-spellings", 192),
    ("grammar", 424),
    ("host-patterns", 48),
    ("module-tables", 141),
    ("octets", 421),
    ("percent-utf8", 283),
    ("rfc-examples", 50),
    ("sampled", 300),
    ("writes", 322),
];

/// The formats and the cases of each.
const FORMATS: [(&str, usize); 3] = [("array-index", 302), ("fragment", 1774), ("pointer", 1827)];

/// A case that holds a lone surrogate marks `lone_surrogates`. A value to write that holds one is
/// refused for `ENCODING`, which marks that capability too: the port has no token to refuse.
fn marks(case: &Case) -> (bool, bool) {
    let lone = matches!(case.asked, Asked::LoneSurrogates | Asked::LoneValue);
    let encoding = matches!(case.asked, Asked::LoneValue)
        && matches!(&case.answer, Answer::Reason(reason, None) if reason == "ENCODING");
    (lone, encoding)
}

#[test]
fn the_port_answers_every_case() {
    let suite = suite::read(&suite::directory(
        "ltr8-jsonpointer",
        "LTR8_HUB_JSONPOINTER",
    ));
    let mut failures = Vec::new();
    let (mut skipped, mut lone, mut encoding) = (0, 0, 0);
    let mut octets = 0;
    let mut unspeakable = 0;
    let mut families: BTreeMap<&str, usize> = BTreeMap::new();
    let mut formats: BTreeMap<&str, usize> = BTreeMap::new();
    for case in &suite.cases {
        let family = case.id.split('.').next().expect("a family");
        *families.entry(family).or_default() += 1;
        *formats.entry(case.format.as_str()).or_default() += 1;
        // The port declares that it lacks `lone_surrogates` and `ENCODING`, and skips what either
        // marks and nothing else.
        let (marks_lone, marks_encoding) = marks(case);
        lone += usize::from(marks_lone);
        encoding += usize::from(marks_encoding);
        if marks_lone || marks_encoding {
            skipped += 1;
            continue;
        }
        if matches!(case.asked, Asked::Octets(_)) {
            octets += 1;
        }
        match judge(case) {
            Ok(Asking::Asked) => {}
            Ok(Asking::Unspeakable) => unspeakable += 1,
            Err(what) => failures.push(format!("{}: {what}", case.id)),
        }
    }
    let ran = suite.cases.len() - skipped;
    println!(
        "{} files, {ran} cases run, {} passed, {skipped} skipped for the capabilities \
         lone_surrogates \
         ({lone}) and ENCODING ({encoding}), {} faults; {unspeakable} of those run state an option \
         that a u64 cannot hold",
        suite.files,
        ran - failures.len(),
        suite.faults.len()
    );
    assert!(suite.faults.is_empty(), "{:#?}", suite.faults);
    assert!(
        failures.is_empty(),
        "{} failed: {failures:#?}",
        failures.len()
    );
    // The counts are of the commit that the suite is pinned to, so that none goes unasked unseen.
    assert_eq!(families, BTreeMap::from(FAMILIES));
    assert_eq!(formats, BTreeMap::from(FORMATS));
    assert_eq!(
        (suite.files, suite.cases.len(), ran, skipped),
        (19, 3903, 3781, 122)
    );
    // The README's table of capabilities is held to the cases that mark each, and a declaration
    // that marks no case, or a skip that none marks, is a failure.
    assert_eq!(
        suite.capabilities,
        BTreeMap::from([
            ("ENCODING".to_owned(), 16),
            ("lone_surrogates".to_owned(), 122),
            ("octets".to_owned(), 522)
        ])
    );
    assert_eq!((lone, encoding), (122, 16));
    assert!(
        encoding > 0 && lone > 0,
        "each declaration marks a case of the suite"
    );
    assert_eq!(
        octets, 522,
        "the cases of octets are run, and none is skipped"
    );
    assert_eq!(
        unspeakable, 4,
        "the cases of an option below 0 are run, as refusals of the options"
    );
}

/// A suite of another version of the case format is refused, and the message names the one found.
#[test]
fn a_suite_of_another_version_is_refused_by_name() {
    let readme = |line: &str| format!("# The suite\n\n{line}\n\n## The version\n");
    assert_eq!(
        suite::check_version(&readme(
            "The cases are written to version 2 of the case format."
        )),
        Ok(())
    );
    assert_eq!(
        suite::check_version(&readme(
            "The cases are written to version 3 of the case format."
        )),
        Err("the suite is of version 3 of the case format, and this reader reads 2".into())
    );
    assert_eq!(
        suite::check_version("# The suite\n"),
        Err("the suite's README states no version of the case format".into())
    );
}

/// A suite that is not fetched fails the tests, and is never skipped.
#[test]
#[should_panic(expected = "run scripts/fetch-references.sh")]
fn a_suite_that_is_not_fetched_fails() {
    suite::cases_in(Path::new("/nonexistent/hub"));
}

/// An option the reader passed over would leave a case that passes for another reason.
#[test]
fn a_case_of_an_option_not_known_fails() {
    let judged = |options: Value| {
        judge(&Case {
            id: "a-case".into(),
            format: "pointer".into(),
            options: options.as_object().expect("an object").clone(),
            asked: Asked::Options,
            answer: Answer::Options,
        })
        .map(|_| ())
    };
    assert_eq!(judged(json!({ "max_length": 5, "min_length": 6 })), Ok(()));
    let refusal = judged(json!({ "max_length": 5, "allow_space": true })).expect_err("a fault");
    assert!(refusal.contains("does not know"), "{refusal}");
    let refusal = judged(json!({ "max_length": "5" })).expect_err("a fault");
    assert!(refusal.contains("no whole number"), "{refusal}");
}

/// A token or a value to write is asked of no option, and a case that states one is a fault of the
/// suite, which the reader says and does not pass over.
#[test]
fn a_case_of_a_token_or_a_value_with_options_fails() {
    let token = |options: Value| Case {
        id: "a-case".into(),
        format: "array-index".into(),
        options: options.as_object().expect("an object").clone(),
        asked: Asked::Text("0".into()),
        answer: Answer::Accepted(
            json!({ "after_last": false, "array_index": true, "value": 0 }),
            None,
        ),
    };
    let value = |options: Value| Case {
        id: "a-case".into(),
        format: "pointer".into(),
        options: options.as_object().expect("an object").clone(),
        asked: Asked::Value(json!(["a"])),
        answer: Answer::Written("/a".into()),
    };
    assert!(judge(&token(json!({}))).is_ok());
    assert!(judge(&value(json!({}))).is_ok());
    for options in [
        json!({ "max_length": 5 }),
        json!({ "min_length": 0 }),
        json!({ "x": 1 }),
    ] {
        let fault = judge(&token(options.clone())).expect_err("a fault");
        assert!(fault.contains("no option"), "{fault}");
        let fault = judge(&value(options)).expect_err("a fault");
        assert!(fault.contains("no option is asked"), "{fault}");
    }
}

/// A member of an answer that the contract does not name is a fault, and not left unread.
#[test]
fn an_unknown_member_of_an_answer_fails() {
    let token = |accepted: Value| Case {
        id: "a-case".into(),
        format: "array-index".into(),
        options: Map::new(),
        asked: Asked::Text("0".into()),
        answer: Answer::Accepted(accepted, None),
    };
    let known = json!({ "after_last": false, "array_index": true, "value": 0 });
    assert!(judge(&token(known)).is_ok());
    let extra = json!({ "after_last": false, "array_index": true, "value": 0, "extra": true });
    let fault = judge(&token(extra)).expect_err("a fault");
    assert!(
        fault.contains("extra") && fault.contains("does not name"),
        "{fault}"
    );
}

/// A stated index that is past the end of its text is a fault of the suite, and not an index
/// that clamps.
#[test]
fn an_index_past_the_end_of_its_text_is_a_fault() {
    let case = |index| Case {
        id: "a-case".into(),
        format: "pointer".into(),
        options: Map::new(),
        asked: Asked::Text("a~".into()),
        answer: Answer::Reason("START".into(), Some(index)),
    };
    // `a~` is refused at its start, and an index past its two characters is a fault whatever the
    // library says.
    assert!(judge(&case(0)).is_ok());
    let fault = judge(&case(3)).expect_err("a fault");
    assert!(fault.contains("past the end"), "{fault}");
}

/// A wrong answer in a case, of each kind, is found by the reader. `ltr8cases.py plant` does the
/// same to a copy of the whole suite, which `scripts/test-planted.sh` runs.
#[test]
fn a_wrong_answer_fails() {
    let case = |format: &str, input: &str, answer: Answer, options: Value| Case {
        id: "a-case".into(),
        format: format.into(),
        options: options.as_object().expect("an object").clone(),
        asked: Asked::Text(input.into()),
        answer,
    };
    let reason = |reason: &str, index| Answer::Reason(reason.into(), Some(index));
    let constraint = |name: &str| Answer::Constraint(name.into());
    let accepted = |tokens: Value, written: &str| Answer::Accepted(tokens, Some(written.into()));
    let none = || json!({});

    // The right answers, so that each wrong one below fails for what it plants.
    assert!(judge(&case("pointer", "a", reason("START", 0), none())).is_ok());
    assert!(judge(&case("pointer", "/a~2", reason("ESCAPE", 2), none())).is_ok());
    assert!(judge(&case("fragment", "/a%4", reason("PERCENT", 2), none())).is_ok());
    assert!(judge(&case("fragment", "/a b", reason("CHARACTER", 2), none())).is_ok());
    assert!(
        judge(&case(
            "pointer",
            "/a~0",
            accepted(json!(["a~"]), "/a~0"),
            none()
        ))
        .is_ok()
    );
    assert!(
        judge(&case(
            "fragment",
            "/a%2Fb",
            accepted(json!(["a", "b"]), "/a/b"),
            none()
        ))
        .is_ok()
    );
    assert!(
        judge(&case(
            "pointer",
            "/ab",
            constraint("max_length"),
            json!({ "max_length": 2 })
        ))
        .is_ok()
    );

    // The reason, the index, the constraint, the tokens, the written text and the verdict.
    let wrong = [
        case("pointer", "a", reason("ESCAPE", 0), none()),
        case("pointer", "a", reason("START", 1), none()),
        case("pointer", "/a~2", reason("ESCAPE", 3), none()),
        case("fragment", "/a%4", reason("PERCENT", 3), none()),
        case("fragment", "/a%4", reason("CHARACTER", 2), none()),
        case("pointer", "/a~0", accepted(json!(["a"]), "/a~0"), none()),
        case("pointer", "/a~0", accepted(json!(["a~"]), "/a~1"), none()),
        case(
            "fragment",
            "/a%2Fb",
            accepted(json!(["a/b"]), "/a/b"),
            none(),
        ),
        case(
            "fragment",
            "/a%2Fb",
            accepted(json!(["a", "b"]), "/a%2Fb"),
            none(),
        ),
        case("pointer", "/ab", Answer::Options, none()),
        case("pointer", "a", accepted(json!([]), ""), none()),
        case(
            "pointer",
            "/ab",
            constraint("min_length"),
            json!({ "max_length": 2 }),
        ),
        case(
            "pointer",
            "/ab",
            constraint("max_length"),
            json!({ "max_length": 3 }),
        ),
        case(
            "pointer",
            "/ab",
            Answer::Options,
            json!({ "max_length": 2 }),
        ),
    ];
    for case in wrong {
        let input = match &case.asked {
            Asked::Text(text) => text.clone(),
            _ => unreachable!(),
        };
        assert!(judge(&case).is_err(), "{input}");
    }
}

fn judge(case: &Case) -> Result<Asking, String> {
    match case.format.as_str() {
        "array-index" => return judge_token(case),
        "pointer" | "fragment" => {}
        other => {
            return Err(format!(
                "is of the format {other}, which this reader does not know"
            ));
        }
    }
    let fragment = case.format == "fragment";
    if let Asked::Value(value) = &case.asked {
        // A value is written, and no option is asked of a write.
        if !case.options.is_empty() {
            return Err("is a value to write, which no option is asked of".into());
        }
        return judge_value(case, value, fragment);
    }
    let made = make(fragment, &case.options)?;
    let format = match (made, &case.answer) {
        (Made::Format(_), Answer::Options) => return Err("the options are not refused".into()),
        (Made::Format(format), _) => format,
        (Made::Refused, Answer::Options) => return Ok(Asking::Asked),
        (Made::Unspeakable, Answer::Options) => return Ok(Asking::Unspeakable),
        _ => return Err("the options are refused".into()),
    };
    let (text, units): (Vec<u8>, Option<&str>) = match &case.asked {
        Asked::Text(text) => (text.as_bytes().to_vec(), Some(text)),
        Asked::Octets(octets) => (octets.clone(), None),
        _ => return Err("asks nothing".into()),
    };
    let (expected, tokens) = match &case.answer {
        Answer::Accepted(tokens, _) => {
            let tokens = strings(tokens)?;
            (Said::Accepted(tokens.clone()), Some(tokens))
        }
        Answer::Reason(reason, index) => (
            Said::Reason(
                reason_named(reason, fragment)?,
                byte_index(units, &text, index.ok_or("states no index")?)?,
            ),
            None,
        ),
        Answer::Constraint(constraint) => (Said::Constraint(constraint_named(constraint)?), None),
        Answer::Options | Answer::Written(_) => return Err("states no answer to a read".into()),
    };
    let accepted = tokens.is_some();

    // The same text inside a larger one, read from a slice of it, as if it were all there is.
    // What stands before and after changes no answer, and an index counts from the slice.
    let mut said = vec![("bytes", ask(&format, &text))];
    for (before, after) in [
        ("", ""),
        ("A", "A"),
        ("/", "/"),
        ("~", "~"),
        ("%", "%2"),
        ("\u{e9}", "\u{e9}"),
        ("#/a", ""),
    ] {
        let mut larger = before.as_bytes().to_vec();
        larger.extend(&text);
        larger.extend(after.as_bytes());
        let slice = &larger[before.len()..before.len() + text.len()];
        said.push(("a slice of bytes", ask(&format, slice)));
    }
    if let Some(text) = units {
        said.push(("text", ask(&format, text)));
        said.push(("owned text", ask(&format, &text.to_owned())));
    }
    // A plain read of a case with no option.
    if case.options.is_empty() {
        let plain = |text: &[u8]| {
            said_of(if fragment {
                JsonPointerFormat::FRAGMENT.read(text)
            } else {
                JsonPointerFormat::STANDARD.read(text)
            })
        };
        said.push(("the plain read of bytes", plain(&text)));
        if let Some(text) = units {
            said.push(("the plain read of a text", {
                said_of(if fragment {
                    JsonPointerFormat::FRAGMENT.read(text)
                } else {
                    JsonPointerFormat::STANDARD.read(text)
                })
            }));
            if !fragment {
                said.push(("from_str", said_of(text.parse::<JsonPointer>())));
            }
        }
        let built = if fragment {
            JsonPointerFormat::builder().form(Form::Fragment).build()
        } else {
            JsonPointerFormat::builder().build()
        }
        .map_err(|e| e.to_string())?;
        said.push(("a format built with no option", ask(&built, &text)));
        if built != format {
            return Err("a format of no option is not the format of the plain reads".into());
        }
        let plain_valid = if fragment {
            JsonPointerFormat::FRAGMENT.is_valid(&text)
        } else {
            JsonPointerFormat::STANDARD.is_valid(&text)
        };
        if plain_valid != accepted {
            return Err(format!("the plain is_valid answered {}", !accepted));
        }
    }
    for (entry, said) in said {
        if said != expected {
            return Err(format!("{entry}: expected {expected:?}, answered {said:?}"));
        }
    }
    if format.is_valid(&text) != accepted {
        return Err(format!("is_valid answered {}", !accepted));
    }
    // The write of a text as given, of every case of a text: appended as given where the read
    // takes it, or refused as the read refuses it, its index too, with nothing appended.
    if let Some(given) = units {
        let read = format.read(given).map(|_| ());
        let mut into = String::from("held");
        let mut octets = b"held".to_vec();
        let answers = [
            format.write_str(&mut into, given),
            format.write_str(&mut octets, given),
        ];
        let wrote = if read.is_ok() {
            format!("held{given}")
        } else {
            "held".to_owned()
        };
        if answers != [read; 2]
            || into != wrote
            || octets != wrote.as_bytes()
            || format.is_writable_str(given) != read.is_ok()
        {
            return Err(format!(
                "write_str: expected {read:?}, answered {answers:?}"
            ));
        }
    }
    if let (Answer::Accepted(_, written), Some(tokens)) = (&case.answer, tokens) {
        let written = written.as_deref().ok_or("states no written text")?;
        let pointer = match format.read(&text) {
            Ok(pointer) => pointer,
            Err(error) => return Err(format!("the read refuses an accepted text: {error:?}")),
        };
        accepted_asks(
            &format,
            &text,
            &pointer,
            &tokens,
            written,
            fragment,
            &case.options,
        )?;
    }
    Ok(Asking::Asked)
}

/// The questions that every accepted case of a pointer or a fragment asks.
fn accepted_asks(
    format: &JsonPointerFormat,
    text: &[u8],
    pointer: &JsonPointer,
    tokens: &[String],
    written: &str,
    fragment: bool,
    options: &Map<String, Value>,
) -> Result<(), String> {
    let wrote = if fragment {
        pointer.to_fragment()
    } else {
        pointer.as_str().to_owned()
    };
    if wrote != written {
        return Err(format!("expected the text {written}, wrote {wrote}"));
    }
    // The format writes what it read, and its parts, to the text stated, into a text and into
    // octets; or refuses each alike, for a length, where its bound judges the spelling (the write
    // rule's one exception), and writes nothing.
    let mut into = String::from("before");
    let mut octets = b"before".to_vec();
    let by_value = format.write(&mut into, pointer);
    let by_parts = format.write_parts(&mut String::new(), tokens);
    let into_octets = format.write(&mut octets, pointer);
    if by_value != by_parts || by_value != into_octets {
        return Err(format!(
            "the writes part: {by_value:?} {by_parts:?} {into_octets:?}"
        ));
    }
    if format.is_writable(pointer) != by_value.is_ok()
        || format.is_writable_parts(tokens) != by_value.is_ok()
    {
        return Err("is_writable answers otherwise than the write".into());
    }
    match by_value {
        Ok(()) => {
            if into != format!("before{written}") || octets != format!("before{written}").as_bytes()
            {
                return Err(format!("the format wrote {into}"));
            }
        }
        Err(JsonPointerParserError::Length { count, .. }) => {
            if into != "before" || octets != b"before" {
                return Err("a refused write wrote".into());
            }
            if count != written.chars().count() as u64 {
                return Err(format!("a write's length counted {count}"));
            }
            if format.is_valid(written) {
                return Err("a write refused for a length its read admits".into());
            }
        }
        Err(other) => return Err(format!("the format refused to write: {other:?}")),
    }
    // The text as given goes both ways under every option.
    let mut again = String::new();
    let as_given = std::str::from_utf8(text).map_err(|e| e.to_string())?;
    format
        .write_str(&mut again, as_given)
        .map_err(|e| format!("write_str: {e:?}"))?;
    if again != as_given {
        return Err("write_str wrote another text".into());
    }
    if !fragment && pointer.to_string() != written {
        return Err("Display wrote another text".into());
    }
    // The text written, read again under the case's `max_length` and no `min_length`.
    let mut builder = if fragment {
        JsonPointerFormat::builder().form(Form::Fragment)
    } else {
        JsonPointerFormat::builder()
    };
    if let Some(max) = options.get("max_length") {
        builder = builder.max_length(max.as_u64().ok_or("no max_length")?);
    }
    let again = builder.build().map_err(|e| e.to_string())?.read(written);
    if again.as_ref() != Ok(pointer) {
        return Err(format!("the text written reads as {again:?}"));
    }
    let made = JsonPointer::from_tokens(tokens);
    if made.tokens().collect::<Vec<_>>() != tokens {
        return Err("the pointer made of the tokens gives others".into());
    }
    if made != *pointer || hash_of(&made) != hash_of(pointer) {
        return Err("the pointer made of the tokens is not the pointer read".into());
    }
    if pointer.tokens().collect::<Vec<_>>() != tokens {
        return Err("the pointer read gives other tokens".into());
    }
    match tokens.split_last() {
        Some((last, rest)) => {
            let parent = pointer
                .parent()
                .ok_or("a pointer of a token has no parent")?;
            if parent.as_str() != JsonPointer::from_tokens(rest).as_str() {
                return Err("the parent is not the pointer of all the tokens but the last".into());
            }
            if parent.child(last) != *pointer {
                return Err("the parent's child with the last token is not the pointer".into());
            }
        }
        None => {
            if pointer.parent().is_some() || !pointer.as_str().is_empty() {
                return Err("the pointer of no token has a parent or a text".into());
            }
        }
    }
    if JsonPointer::default().as_str() != ""
        || JsonPointer::from_tokens(Vec::<&str>::new()).as_str() != ""
    {
        return Err("the pointer of no tokens has a text".into());
    }
    Ok(())
}

fn hash_of(pointer: &JsonPointer) -> u64 {
    use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
    BuildHasherDefault::<DefaultHasher>::default().hash_one(pointer)
}

/// A value of tokens is written as a pointer or as a fragment.
fn judge_value(case: &Case, value: &Value, fragment: bool) -> Result<Asking, String> {
    let Answer::Written(written) = &case.answer else {
        return Err("is no write that this port has".into());
    };
    let tokens = strings(value)?;
    let pointer = JsonPointer::from_tokens(&tokens);
    let wrote = if fragment {
        pointer.to_fragment()
    } else {
        pointer.as_str().to_owned()
    };
    if wrote != *written {
        return Err(format!("expected {written}, wrote {wrote}"));
    }
    // A write is asked of no option, so the format of the greatest bound writes the tokens, and
    // the pointer of them, to the same text: a value the suite writes may be longer than the
    // default bound, which a format's write is held to.
    let format = if fragment {
        JsonPointerFormat::builder()
            .form(Form::Fragment)
            .max_length(65536)
    } else {
        JsonPointerFormat::builder().max_length(8192)
    }
    .build()
    .map_err(|e| e.to_string())?;
    let (mut by_parts, mut by_value) = (String::new(), String::new());
    format
        .write_parts(&mut by_parts, &tokens)
        .map_err(|e| format!("write_parts: {e:?}"))?;
    format
        .write(&mut by_value, &pointer)
        .map_err(|e| format!("write: {e:?}"))?;
    if by_parts != *written || by_value != *written {
        return Err(format!("the format wrote {by_parts} and {by_value}"));
    }
    if pointer.tokens().collect::<Vec<_>>() != tokens {
        return Err("the pointer made gives other tokens".into());
    }
    Ok(Asking::Asked)
}

/// The tokens of an `array-index` case, which are a token alone.
fn judge_token(case: &Case) -> Result<Asking, String> {
    let (Asked::Text(token), Answer::Accepted(Value::Object(accepted), None)) =
        (&case.asked, &case.answer)
    else {
        return Err("is no question of a token".into());
    };
    if !case.options.is_empty() {
        return Err("is a question of a token, which has no option".into());
    }
    if let Some(unknown) = accepted
        .keys()
        .find(|key| !matches!(key.as_str(), "array_index" | "value" | "after_last"))
    {
        return Err(format!(
            "states the member {unknown}, which the contract does not name"
        ));
    }
    let member = |name: &str| accepted.get(name).ok_or(format!("states no {name}"));
    let is_index = member("array_index")?
        .as_bool()
        .ok_or("array_index is no boolean")?;
    let after_last = member("after_last")?
        .as_bool()
        .ok_or("after_last is no boolean")?;
    let value = accepted
        .get("value")
        .map(|v| v.as_u64().ok_or("value is no integer"));
    if is_array_index(token) != is_index {
        return Err(format!("is_array_index answered {}", !is_index));
    }
    if is_after_last(token) != after_last {
        return Err(format!("is_after_last answered {}", !after_last));
    }
    let expected = value.transpose()?;
    if array_index(token) != expected {
        return Err(format!("array_index answered {:?}", array_index(token)));
    }
    if expected.is_some() && !is_index {
        return Err("states a value of what is no index".into());
    }
    Ok(Asking::Asked)
}

/// The suite counts code points, and the library counts the bytes of a text, which is the same
/// text as UTF-8 or the octets of a case that states some.
fn byte_index(text: Option<&str>, octets: &[u8], index: usize) -> Result<usize, String> {
    match text {
        Some(text) => {
            if index > text.chars().count() {
                return Err(format!(
                    "states the index {index}, past the end of its text"
                ));
            }
            Ok(text.chars().take(index).map(char::len_utf8).sum())
        }
        None if index > octets.len() => Err(format!(
            "states the index {index}, past the end of its octets"
        )),
        None => Ok(index),
    }
}

fn make(fragment: bool, options: &Map<String, Value>) -> Result<Made, String> {
    let mut builder = if fragment {
        JsonPointerFormat::builder().form(Form::Fragment)
    } else {
        JsonPointerFormat::builder()
    };
    for (name, value) in options {
        if !matches!(name.as_str(), "min_length" | "max_length") {
            return Err(format!(
                "has the option {name}, which this reader does not know"
            ));
        }
        let number = value.as_i64().ok_or(format!("{name} is no whole number"))?;
        // A number below 0 cannot be given: the port is not asked it, and so refuses it.
        let Ok(number) = u64::try_from(number) else {
            return Ok(Made::Unspeakable);
        };
        builder = match name.as_str() {
            "min_length" => builder.min_length(number),
            _ => builder.max_length(number),
        };
    }
    Ok(builder.build().map_or(Made::Refused, Made::Format))
}

/// Asks every read of the format, which agree: the read, the read of the text as given, the fold,
/// each quiet form and the check. What `read` says is the answer.
fn ask<T: AsRef<[u8]> + ?Sized>(format: &JsonPointerFormat, text: &T) -> Said {
    let read = format.read(text);
    let said = said_of(read.clone());
    let str_read = format.read_str(text);
    let folded = format.read_value(text, Vec::new(), |mut tokens, token| {
        tokens.push(token.to_owned());
        tokens
    });
    let quiet = format.try_read(text);
    let quiet_str = format.try_read_str(text);
    let quiet_folded = format.try_read_value(text, 0_usize, |count, _| count + 1);
    let valid = format.is_valid(text);
    let agreed = match &read {
        Ok(pointer) => {
            str_read
                .as_ref()
                .is_ok_and(|read| read.as_bytes() == text.as_ref())
                && folded.as_ref().ok() == Some(&pointer.tokens().map(|t| t.into_owned()).collect())
                && quiet.as_ref() == Some(pointer)
                && quiet_str.is_some_and(|read| read.as_bytes() == text.as_ref())
                && quiet_folded == Some(pointer.tokens().count())
                && valid
                && format.is_writable_str(str_read.as_ref().unwrap())
        }
        Err(error) => {
            str_read.as_ref().err() == Some(error)
                && folded.as_ref().err() == Some(error)
                && quiet.is_none()
                && quiet_str.is_none()
                && quiet_folded.is_none()
                && !valid
        }
    };
    assert!(agreed, "the reads of {:?} part", text.as_ref());
    said
}

fn said_of(answer: Result<JsonPointer, JsonPointerParserError>) -> Said {
    match answer {
        Ok(pointer) => Said::Accepted(pointer.tokens().map(|t| t.into_owned()).collect()),
        Err(JsonPointerParserError::Syntax { reason, index, .. }) => Said::Reason(
            match reason {
                Reason::Character => "CHARACTER",
                Reason::Percent => "PERCENT",
                Reason::Encoding => "ENCODING",
                Reason::Start => "START",
                Reason::Escape => "ESCAPE",
                other => panic!("{other:?} is no reason of the suite"),
            },
            index,
        ),
        Err(JsonPointerParserError::Length { constraint, .. }) => {
            Said::Constraint(match constraint {
                Constraint::MinLength => "min_length",
                Constraint::MaxLength => "max_length",
                other => panic!("{other:?} is no option of the suite"),
            })
        }
        Err(other) => panic!("{other:?} is no refusal of the suite"),
    }
}

fn strings(value: &Value) -> Result<Vec<String>, String> {
    let Value::Array(tokens) = value else {
        return Err("is no list of tokens".into());
    };
    tokens
        .iter()
        .map(|token| {
            token
                .as_str()
                .map(str::to_owned)
                .ok_or("a token is no string".into())
        })
        .collect()
}

fn reason_named(name: &str, fragment: bool) -> Result<&'static str, String> {
    let known = ["CHARACTER", "PERCENT", "ENCODING", "START", "ESCAPE"];
    let found = known.into_iter().find(|known| *known == name);
    match found {
        Some("CHARACTER" | "PERCENT") if !fragment => {
            Err(format!("has the reason {name} of a pointer"))
        }
        Some(found) => Ok(found),
        None => Err(format!(
            "has the reason {name}, which this reader does not know"
        )),
    }
}

fn constraint_named(name: &str) -> Result<&'static str, String> {
    let known = ["min_length", "max_length"];
    let found = known.into_iter().find(|known| *known == name);
    found.ok_or(format!(
        "has the constraint {name}, which this reader does not know"
    ))
}
