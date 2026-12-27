//! Asks the library every case of the hub's conformance suite but those of a lone surrogate.
//!
//! A case is asked in two steps: every answer the port gives of it is gathered first ([`observe`]),
//! and then compared with the case ([`compare`]). So each comparison can be handed a wrong answer
//! in place of the port's, which the reader's own tests do.

mod suite;

use std::collections::BTreeMap;
use std::path::Path;

use ltr8_jsonpointer::{
    Constraint, Form, JsonPointer, JsonPointerFormat, JsonPointerParserError, Reason, array_index,
    is_after_last, is_array_index,
};
use serde_json::{Map, Value, json};
use suite::{Answer, Asked, Case};

/// The kinds of refusal that the contract tells apart. The README lists no limit, so the port has
/// no refusal of that kind.
#[derive(Debug, Clone, Copy, PartialEq)]
enum Kind {
    Syntax,
    Constraint,
    /// A value that the form cannot spell, for a writer's reason. No write of the port gives one:
    /// a token is a `str`, which holds no lone surrogate.
    Unwritable,
}

/// A refusal in the suite's terms: its kind, its reason or constraint, its index where it names
/// one, and its count and bound where it carries them.
#[derive(Debug, Clone, PartialEq)]
struct Refused {
    kind: Kind,
    name: &'static str,
    index: Option<usize>,
    count: Option<u64>,
    bound: Option<u64>,
}

/// What a read answers, in the suite's terms. An accepted text gives its tokens.
#[derive(Debug, Clone, PartialEq)]
enum Said {
    Accepted(Vec<String>),
    Refused(Refused),
}

/// How a case's options come out.
enum Made {
    Format(JsonPointerFormat),
    Refused,
    /// An option that a `u64` holds no value for, below 0, so that no program can give it.
    Unspeakable,
}

#[derive(Debug, PartialEq)]
enum Asking {
    Asked,
    Unspeakable,
    /// An accepted case whose `written` breaks a length that its text keeps.
    OutOfBounds,
}

/// The families of the suite and the cases of each, as the hub's README states them.
const FAMILIES: [(&str, usize); 19] = [
    ("array-index", 167),
    ("beyond-ascii", 508),
    ("choice-array-index-bound", 16),
    ("choice-fragment-input", 16),
    ("choice-length-limit", 299),
    ("choice-lone-surrogates", 74),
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
const FORMATS: [(&str, usize); 3] = [("array-index", 302), ("fragment", 1838), ("pointer", 1891)];

/// The capabilities the port declares that it lacks, and the cases of each that it skips. A case
/// may mark both, and is counted under each: every case of `LONE_SURROGATE` is a value whose token
/// is written as its code points, which marks `lone_surrogates` too. No `str` of Rust's holds a
/// lone surrogate, so the port has neither a text that holds one nor a token to refuse. It reads
/// octets, a write takes both options, and a refusal carries its reason or constraint and a
/// length's count, so it declares none of `octets`, `write_options`, `write_reasons` and `count`.
const DECLARED: [(&str, usize); 2] = [("LONE_SURROGATE", 30), ("lone_surrogates", 136)];

/// The writer's reasons that the README lists, which a write gives with the refusal of a value it
/// cannot write.
const WRITER_REASONS: [&str; 1] = ["LONE_SURROGATE"];

/// The cases run that state an option below 0, which no `u64` holds, so that they run as refusals
/// of the options.
const UNSPEAKABLE: usize = 4;

/// The accepted cases whose `written` breaks a length that their text keeps, which the README's
/// The length of a text lists: `choice-length-limit.fragment.as-written.6` and `.7`.
const OUT_OF_BOUNDS: usize = 2;

/// The capabilities that a case marks, by its content.
fn marks(case: &Case) -> Vec<&'static str> {
    let mut marked = Vec::new();
    if matches!(case.asked, Asked::Octets(_)) {
        marked.push("octets");
    }
    if matches!(case.asked, Asked::LoneSurrogates | Asked::LoneValue) {
        marked.push("lone_surrogates");
    }
    let value = matches!(case.asked, Asked::Value(_) | Asked::LoneValue);
    if let (true, Answer::Reason(reason, _)) = (value, &case.answer) {
        if let Some(known) = WRITER_REASONS.iter().find(|known| **known == reason) {
            marked.push(*known);
        }
    }
    if value {
        if !case.options.is_empty() {
            marked.push("write_options");
        }
        if !matches!(case.answer, Answer::Written(_)) {
            marked.push("write_reasons");
        }
    }
    if matches!(case.answer, Answer::Constraint(_, Some(_))) {
        marked.push("count");
    }
    marked
}

#[test]
fn the_port_answers_every_case() {
    let suite = suite::read(&suite::directory(
        "ltr8-jsonpointer",
        "LTR8_HUB_JSONPOINTER",
    ));
    let mut failures = Vec::new();
    let mut skipped: BTreeMap<&str, usize> = BTreeMap::new();
    let mut marked: BTreeMap<&str, usize> = BTreeMap::new();
    let (mut ran, mut skips, mut octets, mut unspeakable, mut out_of_bounds) = (0, 0, 0, 0, 0);
    let mut families: BTreeMap<&str, usize> = BTreeMap::new();
    let mut formats: BTreeMap<&str, usize> = BTreeMap::new();
    for case in &suite.cases {
        let family = case.id.split('.').next().expect("a family");
        *families.entry(family).or_default() += 1;
        *formats.entry(case.format.as_str()).or_default() += 1;
        let capabilities = marks(case);
        for capability in &capabilities {
            *marked.entry(capability).or_default() += 1;
        }
        // The port declares that it lacks these, and skips what either marks and nothing else.
        let lacked: Vec<&str> = capabilities
            .iter()
            .copied()
            .filter(|name| DECLARED.iter().any(|(declared, _)| declared == name))
            .collect();
        if !lacked.is_empty() {
            skips += 1;
            for lacked in lacked {
                *skipped.entry(lacked).or_default() += 1;
            }
            continue;
        }
        ran += 1;
        octets += usize::from(matches!(case.asked, Asked::Octets(_)));
        match judge(case) {
            Ok(Asking::Asked) => {}
            Ok(Asking::Unspeakable) => unspeakable += 1,
            Ok(Asking::OutOfBounds) => out_of_bounds += 1,
            Err(what) => failures.push(format!("{}: {what}", case.id)),
        }
    }
    println!(
        "{} files, {ran} cases run, {} passed, {skips} skipped, each marked by a declaration \
         ({skipped:?}), {} faults; {unspeakable} of those run state an option that a u64 cannot \
         hold, and {out_of_bounds} a spelling out of bounds",
        suite.files,
        ran - failures.len(),
        suite.faults.len()
    );
    // Every fault, every failure and every count that differs is reported at once, so that a
    // suite with several wrong things in it names each.
    let mut wrong: Vec<String> = suite.faults.clone();
    wrong.extend(failures);
    let mut held = |what: &str, same: bool, found: String| {
        if !same {
            wrong.push(format!("{what}: {found}"));
        }
    };
    // The counts are of the commit that the suite is pinned to, so that none goes unasked unseen.
    held(
        "the families",
        families == BTreeMap::from(FAMILIES),
        format!("{families:?}"),
    );
    held(
        "the formats",
        formats == BTreeMap::from(FORMATS),
        format!("{formats:?}"),
    );
    let counts = (suite.files, suite.cases.len(), ran, skips);
    held(
        "files, cases, run and skipped",
        counts == (19, 4031, 3895, 136),
        format!("{counts:?}"),
    );
    // The README's table of capabilities is held to the cases that mark each: the table is what
    // the cases hold, a declaration that marks no case is a failure, and so is a skip that none
    // marks.
    let table: BTreeMap<&str, usize> = suite
        .capabilities
        .iter()
        .map(|(name, count)| (name.as_str(), *count))
        .collect();
    held(
        "README.md: the table of capabilities is what the cases mark",
        table == marked,
        format!("{table:?} against {marked:?}"),
    );
    let pinned = BTreeMap::from([
        ("LONE_SURROGATE", 30),
        ("count", 148),
        ("lone_surrogates", 136),
        ("octets", 522),
        ("write_options", 108),
        ("write_reasons", 85),
    ]);
    held("the capabilities", table == pinned, format!("{table:?}"));
    // The writer's reasons that the README lists are those this reader gives `Unwritable`, and
    // it lists no limit, which the port has no refusal for.
    let reasons: Vec<&str> = suite.writer_reasons.iter().map(String::as_str).collect();
    held(
        "README.md: the writer's reasons",
        reasons == WRITER_REASONS,
        format!("{reasons:?}"),
    );
    held(
        "README.md: the limits",
        suite.limits.is_empty(),
        format!("{:?}", suite.limits),
    );
    held(
        "each skip is marked",
        skipped == BTreeMap::from(DECLARED),
        format!("{skipped:?}"),
    );
    held(
        "the cases of octets are run, and none is skipped",
        octets == 522,
        format!("{octets}"),
    );
    held(
        "the cases of an option below 0 are run, as refusals of the options",
        unspeakable == UNSPEAKABLE,
        format!("{unspeakable}"),
    );
    held(
        "the spellings out of bounds that the README lists are each refused",
        out_of_bounds == OUT_OF_BOUNDS,
        format!("{out_of_bounds}"),
    );
    assert!(wrong.is_empty(), "{} wrong: {wrong:#?}", wrong.len());
}

/// A suite of another version of the case format is refused, and the message names the one found.
#[test]
fn a_suite_of_another_version_is_refused_by_name() {
    let readme = |line: &str| format!("# The suite\n\n{line}\n\n## The version\n");
    assert_eq!(
        suite::check_version(&readme(
            "The cases are written to version 3 of the case format."
        )),
        Ok(())
    );
    assert_eq!(
        suite::check_version(&readme(
            "The cases are written to version 2 of the case format."
        )),
        Err("the suite is of version 2 of the case format, and this reader reads 3".into())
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

/// The limits a README lists are read from its table of limits, and not from its table of the
/// ceilings of `max_length`, which are constraints.
#[test]
fn the_limits_are_read_from_their_table_alone() {
    let ceilings =
        "| `max_length` of | Default | Ceiling |\n|---|---:|---:|\n| `pointer` | 1 | 8 |\n";
    let none = format!("## The limits\n\nNo refusal of this library is a limit.\n\n{ceilings}");
    assert!(suite::limits_of(&none).is_empty());
    let one = format!(
        "## The limits\n\n| Refusal | Reads | What it holds | Bound |\n|---|---|---|---|\n\
         | `ESCAPE` | `pointer` | a pointer | 1 |\n\n{ceilings}\n## The choices\n"
    );
    assert_eq!(
        suite::limits_of(&one).into_iter().collect::<Vec<_>>(),
        ["ESCAPE"]
    );
}

fn text_case(format: &str, input: &str, answer: Answer, options: Value) -> Case {
    Case {
        id: "a-case".into(),
        format: format.into(),
        options: options.as_object().expect("an object").clone(),
        asked: Asked::Text(input.into()),
        answer,
    }
}

fn octets_case(format: &str, octets: &[u8], answer: Answer) -> Case {
    Case {
        id: "a-case".into(),
        format: format.into(),
        options: Map::new(),
        asked: Asked::Octets(octets.to_vec()),
        answer,
    }
}

fn value_case(format: &str, tokens: Value, options: Value, answer: Answer) -> Case {
    Case {
        id: "a-case".into(),
        format: format.into(),
        options: options.as_object().expect("an object").clone(),
        asked: Asked::Value(tokens),
        answer,
    }
}

fn token_case(token: &str, accepted: Value) -> Case {
    Case {
        id: "a-case".into(),
        format: "array-index".into(),
        options: Map::new(),
        asked: Asked::Text(token.into()),
        answer: Answer::Accepted(accepted, None),
    }
}

fn accepted(tokens: Value, written: &str) -> Answer {
    Answer::Accepted(tokens, Some(written.into()))
}

fn reason(reason: &str, index: usize) -> Answer {
    Answer::Reason(reason.into(), Some(index))
}

fn length(name: &str, count: u64) -> Answer {
    Answer::Constraint(name.into(), Some(count))
}

/// What a format of these options reads of the text, in the suite's terms.
fn read_with(format: &str, options: Value, text: &str) -> Said {
    let Ok(Made::Format(made)) = make(
        format == "fragment",
        options.as_object().expect("an object"),
    ) else {
        panic!("options that make no format");
    };
    ask(&made, text).read
}

fn refusal(said: Said) -> Refused {
    match said {
        Said::Refused(refused) => refused,
        other => panic!("{other:?} is no refusal"),
    }
}

/// A reader's own tests: each comparison that the reader makes of a read fails a wrong answer put
/// in place of the port's, one part of it at a time, and passes the right one. A comparison that
/// no wrong answer fails would compare nothing, and the suite passing could not show it.
#[test]
fn each_comparison_of_a_read_fails_a_wrong_answer_in_place_of_the_ports() {
    let fails = |expected: &Said, wrong: Said, what: &str| {
        assert!(
            read_differs(expected, &wrong).is_some(),
            "{what}: {wrong:?}"
        );
    };
    // A refusal for a length: its kind, its constraint, its count and its bound.
    let length = Said::Refused(Refused {
        kind: Kind::Constraint,
        name: "max_length",
        index: None,
        count: Some(5),
        bound: Some(3),
    });
    let answered = read_with("pointer", json!({ "max_length": 3 }), "/a~0b");
    assert_eq!(read_differs(&length, &answered), None);
    let answered = refusal(answered);
    for (what, wrong) in [
        (
            "another kind",
            Refused {
                kind: Kind::Syntax,
                ..answered.clone()
            },
        ),
        (
            "another constraint",
            Refused {
                name: "min_length",
                ..answered.clone()
            },
        ),
        (
            "another count",
            Refused {
                count: Some(6),
                ..answered.clone()
            },
        ),
        (
            "no count",
            Refused {
                count: None,
                ..answered.clone()
            },
        ),
        (
            "another bound",
            Refused {
                bound: Some(4),
                ..answered.clone()
            },
        ),
        (
            "no bound",
            Refused {
                bound: None,
                ..answered.clone()
            },
        ),
    ] {
        fails(&length, Said::Refused(wrong), what);
    }
    // The same wrong answers as the port gives them for other texts and options.
    fails(
        &length,
        read_with("pointer", json!({ "max_length": 3 }), "/a~0bc"),
        "a count",
    );
    fails(
        &length,
        read_with("pointer", json!({ "max_length": 4 }), "/a~0b"),
        "a bound",
    );
    fails(
        &length,
        read_with("pointer", json!({ "min_length": 6 }), "/a~0b"),
        "a length",
    );
    fails(
        &length,
        read_with("pointer", json!({}), "/a~0b"),
        "a verdict",
    );
    // The count of a fragment is of its text as written, `%C3%A9` six.
    let fragment = Said::Refused(Refused {
        kind: Kind::Constraint,
        name: "max_length",
        index: None,
        count: Some(7),
        bound: Some(6),
    });
    assert_eq!(
        read_differs(
            &fragment,
            &read_with("fragment", json!({ "max_length": 6 }), "/%C3%A9")
        ),
        None
    );
    fails(
        &fragment,
        read_with("fragment", json!({ "max_length": 6 }), "/%C3%A9%41"),
        "a count of a fragment",
    );

    // A refusal for a reason: its kind, its reason and its index.
    let reason = Said::Refused(Refused {
        kind: Kind::Syntax,
        name: "ESCAPE",
        index: Some(2),
        count: None,
        bound: None,
    });
    let answered = read_with("pointer", json!({}), "/a~2");
    assert_eq!(read_differs(&reason, &answered), None);
    let answered = refusal(answered);
    for (what, wrong) in [
        (
            "another kind",
            Refused {
                kind: Kind::Constraint,
                ..answered.clone()
            },
        ),
        (
            "another reason",
            Refused {
                name: "START",
                ..answered.clone()
            },
        ),
        (
            "another index",
            Refused {
                index: Some(3),
                ..answered.clone()
            },
        ),
        (
            "a count",
            Refused {
                count: Some(4),
                ..answered.clone()
            },
        ),
    ] {
        fails(&reason, Said::Refused(wrong), what);
    }
    fails(
        &reason,
        read_with("pointer", json!({}), "/ab~2"),
        "an index",
    );
    fails(&reason, read_with("pointer", json!({}), "a~2"), "a reason");

    // The tokens read, and the verdict either way.
    let tokens = Said::Accepted(vec!["a~".into(), String::new()]);
    assert_eq!(
        read_differs(&tokens, &read_with("pointer", json!({}), "/a~0/")),
        None
    );
    fails(
        &tokens,
        read_with("pointer", json!({}), "/a~1/"),
        "other tokens read",
    );
    fails(
        &tokens,
        read_with("pointer", json!({}), "/a~0"),
        "a token fewer",
    );
    fails(
        &tokens,
        read_with("pointer", json!({}), "/a~2/"),
        "a refusal of a text read",
    );
    let refused = Said::Refused(Refused {
        kind: Kind::Syntax,
        name: "START",
        index: Some(0),
        count: None,
        bound: None,
    });
    fails(
        &refused,
        read_with("pointer", json!({}), "/a"),
        "a value read of a text refused",
    );
}

/// A reader's own tests of a write: the text written, the verdict, the refusal part by part, a
/// refused write that appends to its sink, and the check of a write, each wrong in place of the
/// port's answer, fail; the right ones pass, and an index of a write is not compared.
#[test]
fn each_comparison_of_a_write_fails_a_wrong_answer_in_place_of_the_ports() {
    let writes = |answer: Result<(), Refused>, appended: &str, check: bool| Writes {
        answers: vec![("a write", answer, format!("{BEFORE}{appended}"))],
        checks: vec![("a check", check)],
    };
    let length = Refused {
        kind: Kind::Constraint,
        name: "max_length",
        index: None,
        count: Some(5),
        bound: Some(3),
    };

    // A value written.
    let written = Wanted::Written("/a~0b".into());
    assert_eq!(
        writes_differ(&written, &writes(Ok(()), "/a~0b", true)),
        None
    );
    for (what, wrong) in [
        ("another text", writes(Ok(()), "/a~1b", true)),
        (
            "a refusal of a value written",
            writes(Err(length.clone()), "", false),
        ),
        // The same, of a check that answers as the case does, so that the verdict alone fails it.
        (
            "a refusal of a value written, checked as writable",
            writes(Err(length.clone()), "", true),
        ),
        ("a check that answers false", writes(Ok(()), "/a~0b", false)),
    ] {
        assert!(writes_differ(&written, &wrong).is_some(), "{what}");
    }
    let over = Writes {
        answers: vec![("a write", Ok(()), "/a~0b".into())],
        checks: Vec::new(),
    };
    assert!(
        writes_differ(&written, &over).is_some(),
        "a sink written over"
    );

    // A value refused.
    let refused = Wanted::Refused(length.clone());
    assert_eq!(
        writes_differ(&refused, &writes(Err(length.clone()), "", false)),
        None
    );
    let at = Refused {
        index: Some(4),
        ..length.clone()
    };
    assert_eq!(
        writes_differ(&refused, &writes(Err(at), "", false)),
        None,
        "an index of a write is not compared"
    );
    for (what, wrong) in [
        (
            "a text written for a refusal",
            writes(Ok(()), "/a~0b", false),
        ),
        (
            "a text written for a refusal, checked as refused",
            writes(Ok(()), "/a~0b", false),
        ),
        (
            "a refused write that appends",
            writes(Err(length.clone()), "/", false),
        ),
        (
            "a check that answers true",
            writes(Err(length.clone()), "", true),
        ),
        (
            "another kind",
            writes(
                Err(Refused {
                    kind: Kind::Syntax,
                    ..length.clone()
                }),
                "",
                false,
            ),
        ),
        (
            "another constraint",
            writes(
                Err(Refused {
                    name: "min_length",
                    ..length.clone()
                }),
                "",
                false,
            ),
        ),
        (
            "another count",
            writes(
                Err(Refused {
                    count: Some(6),
                    ..length.clone()
                }),
                "",
                false,
            ),
        ),
        (
            "another bound",
            writes(
                Err(Refused {
                    bound: Some(4),
                    ..length.clone()
                }),
                "",
                false,
            ),
        ),
    ] {
        assert!(writes_differ(&refused, &wrong).is_some(), "{what}");
    }
    let over = Writes {
        answers: vec![("a write", Err(length.clone()), String::new())],
        checks: Vec::new(),
    };
    assert!(
        writes_differ(&refused, &over).is_some(),
        "a refused write that empties its sink"
    );
    // A writer's reason, given with the refusal of a value that cannot be written.
    let lone = Refused {
        kind: Kind::Unwritable,
        name: "LONE_SURROGATE",
        index: None,
        count: None,
        bound: None,
    };
    let unwritable = Wanted::Refused(lone.clone());
    assert_eq!(
        writes_differ(&unwritable, &writes(Err(lone.clone()), "", false)),
        None
    );
    let encoding = Refused {
        name: "ENCODING",
        ..lone.clone()
    };
    assert!(writes_differ(&unwritable, &writes(Err(encoding), "", false)).is_some());
    let syntax = Refused {
        kind: Kind::Syntax,
        ..lone
    };
    assert!(writes_differ(&unwritable, &writes(Err(syntax), "", false)).is_some());

    // The port's own writes, through the same comparison.
    let Ok(Made::Format(format)) = make(false, json!({ "max_length": 3 }).as_object().unwrap())
    else {
        panic!("a format");
    };
    let pointer = JsonPointer::from_tokens(["a~b"]);
    assert_eq!(
        writes_differ(&refused, &writes_of(&format, &pointer, &["a~b"])),
        None
    );
    let shorter = JsonPointer::from_tokens(["a~"]);
    assert!(
        writes_differ(&refused, &writes_of(&format, &shorter, &["a~"])).is_some(),
        "a count of 4"
    );
}

/// The port's answers of a case, as [`observe`] gathers them.
fn observed(case: &Case) -> Observed {
    observe(case).expect("a case the reader can ask")
}

/// The answers of a text case, which a test changes one at a time.
fn text_of(observed: &mut Observed) -> &mut TextAnswers {
    match observed {
        Observed::Text(_, answers) => answers,
        _ => panic!("no text was read"),
    }
}

/// A reader's own tests of the reads of one format, which the reader holds to agree with `read`:
/// each read answering otherwise, in place of the port's, fails the case, and so does a wrong
/// answer of an entry point that is not a format's read.
#[test]
fn each_read_that_disagrees_fails_the_case() {
    let case = text_case(
        "pointer",
        "/a~0",
        accepted(json!(["a~"]), "/a~0"),
        json!({}),
    );
    let right = observed(&case);
    assert_eq!(compare(&case, &right), Ok(Asking::Asked));
    let fails = |plant: &dyn Fn(&mut Reads), what: &str| {
        let mut wrong = observed(&case);
        plant(&mut text_of(&mut wrong).reads[0].1);
        let fault = compare(&case, &wrong).expect_err(what);
        assert!(fault.contains("disagrees"), "{what}: {fault}");
    };
    fails(&|reads| reads.quiet = None, "try_read answers nothing");
    fails(
        &|reads| reads.quiet = Some(vec!["a".into()]),
        "try_read answers other tokens",
    );
    fails(&|reads| reads.valid = false, "is_valid answers false");
    fails(
        &|reads| reads.given = Ok(false),
        "read_str answers another text",
    );
    fails(
        &|reads| reads.quiet_given = None,
        "try_read_str answers nothing",
    );
    fails(
        &|reads| reads.folded = Ok(vec!["a~".into(), "a~".into()]),
        "read_value folds a token twice",
    );
    fails(
        &|reads| reads.quiet_folded = Some(2),
        "try_read_value counts two tokens",
    );
    // Every read of a refused text refuses it, with the same refusal.
    let case = text_case("pointer", "a", reason("START", 0), json!({}));
    assert_eq!(compare(&case, &observed(&case)), Ok(Asking::Asked));
    let start = refusal(read_with("pointer", json!({}), "a"));
    let fails = |plant: &dyn Fn(&mut Reads), what: &str| {
        let mut wrong = observed(&case);
        plant(&mut text_of(&mut wrong).reads[0].1);
        let fault = compare(&case, &wrong).expect_err(what);
        assert!(fault.contains("disagrees"), "{what}: {fault}");
    };
    fails(&|reads| reads.quiet = Some(Vec::new()), "try_read reads");
    fails(&|reads| reads.valid = true, "is_valid answers true");
    fails(&|reads| reads.given = Ok(true), "read_str reads");
    fails(
        &|reads| {
            reads.given = Err(Refused {
                index: Some(1),
                ..start.clone()
            });
        },
        "read_str refuses elsewhere",
    );
    fails(
        &|reads| reads.quiet_given = Some(true),
        "try_read_str reads",
    );
    fails(&|reads| reads.folded = Ok(Vec::new()), "read_value folds");
    fails(
        &|reads| {
            reads.folded = Err(Refused {
                name: "ESCAPE",
                ..start.clone()
            });
        },
        "read_value refuses otherwise",
    );
    fails(
        &|reads| reads.quiet_folded = Some(0),
        "try_read_value folds",
    );

    // Each way of reading the text: a slice, a text, the plain format, `FromStr`, and the format
    // built with no option, which is the plain one.
    let case = text_case(
        "pointer",
        "/a~0",
        accepted(json!(["a~"]), "/a~0"),
        json!({}),
    );
    let count = text_of(&mut observed(&case)).reads.len();
    for at in 0..count {
        let mut wrong = observed(&case);
        let answers = text_of(&mut wrong);
        answers.reads[at].1.read = Said::Accepted(vec!["a".into()]);
        answers.reads[at].1.quiet = Some(vec!["a".into()]);
        answers.reads[at].1.folded = Ok(vec!["a".into()]);
        let entry = answers.reads[at].0;
        assert!(compare(&case, &wrong).is_err(), "{entry}");
    }
    let mut wrong = observed(&case);
    text_of(&mut wrong).from_str = Some(Said::Accepted(vec!["a".into()]));
    assert!(compare(&case, &wrong).is_err(), "from_str");
    // The case's format of no option is the plain one of its form.
    let Observed::Text(_, answers) = observed(&case) else {
        panic!("no text was read");
    };
    let wrong = Observed::Text(JsonPointerFormat::FRAGMENT, answers);
    assert!(
        compare(&case, &wrong).is_err(),
        "the case's format is another"
    );
    for (what, plant) in [
        (
            "the format built with no option is another",
            Plain {
                built: Ok(JsonPointerFormat::FRAGMENT),
                ..plain_of(false)
            },
        ),
        (
            "the format built with no option is refused",
            Plain {
                built: Err("no format".into()),
                ..plain_of(false)
            },
        ),
        (
            "the default format is another",
            Plain {
                default: Some(JsonPointerFormat::FRAGMENT),
                ..plain_of(false)
            },
        ),
        (
            "the plain format is another",
            Plain {
                named: JsonPointerFormat::FRAGMENT,
                ..plain_of(false)
            },
        ),
    ] {
        let mut wrong = observed(&case);
        text_of(&mut wrong).plain = Some(plant);
        assert!(compare(&case, &wrong).is_err(), "{what}");
    }
}

/// A reader's own tests of what an accepted case asks of the pointer read: its own text, its
/// `Display`, its writes, the read of `written` again, and the pointer made of the tokens, its
/// parent and its child. Each wrong in place of the port's answer fails the case.
#[test]
fn each_question_of_a_pointer_read_fails_a_wrong_answer_in_place_of_the_ports() {
    let case = text_case(
        "pointer",
        "/a/b",
        accepted(json!(["a", "b"]), "/a/b"),
        json!({}),
    );
    assert_eq!(compare(&case, &observed(&case)), Ok(Asking::Asked));
    let fails = |plant: &dyn Fn(&mut ValueRead), what: &str| {
        let mut wrong = observed(&case);
        let value = text_of(&mut wrong).accepted.as_mut().expect("a value read");
        plant(value);
        assert!(compare(&case, &wrong).is_err(), "{what}");
    };
    fails(&|value| value.own = "/a/c".into(), "its own text");
    fails(&|value| value.shown = "/a/c".into(), "its Display");
    fails(
        &|value| value.writes.answers[0].2 = format!("{BEFORE}/a/c"),
        "a write",
    );
    fails(
        &|value| value.writes.checks[1].1 = false,
        "a check of a write",
    );
    fails(
        &|value| value.again = Said::Accepted(vec!["a".into()]),
        "written read again",
    );
    fails(
        &|value| value.structure.made_tokens = vec!["a".into()],
        "the tokens of the pointer made of them",
    );
    fails(
        &|value| value.structure.made_is_read = false,
        "the pointer made of the tokens",
    );
    fails(
        &|value| value.structure.same_hash = false,
        "the hash of the pointer made of the tokens",
    );
    fails(&|value| value.structure.parent = None, "the parent");
    fails(
        &|value| value.structure.parent = Some("/b".into()),
        "the parent's text",
    );
    fails(
        &|value| value.structure.child_is_pointer = false,
        "the parent's child",
    );
    fails(
        &|value| value.structure.empty[0] = "/".into(),
        "the default pointer",
    );
    fails(
        &|value| value.structure.empty[1] = "/".into(),
        "the pointer of no tokens",
    );
    let mut wrong = observed(&case);
    text_of(&mut wrong).accepted = None;
    assert!(compare(&case, &wrong).is_err(), "no value read");
    // The pointer of no token has no parent and no text.
    let case = text_case("pointer", "", accepted(json!([]), ""), json!({}));
    assert_eq!(compare(&case, &observed(&case)), Ok(Asking::Asked));
    let fails = |plant: &dyn Fn(&mut ValueRead), what: &str| {
        let mut wrong = observed(&case);
        plant(text_of(&mut wrong).accepted.as_mut().expect("a value read"));
        assert!(compare(&case, &wrong).is_err(), "{what}");
    };
    fails(
        &|value| value.structure.parent = Some(String::new()),
        "a parent of the pointer of no token",
    );
    fails(
        &|value| {
            value.structure.text = "/".into();
            value.shown = "/".into();
        },
        "a text of the pointer of no token",
    );
    // A spelling out of bounds is refused for the length its `written` breaks, and the format
    // without that length writes it.
    let case = text_case(
        "fragment",
        "/%41%41",
        accepted(json!(["AA"]), "/AA"),
        json!({ "min_length": 7 }),
    );
    assert_eq!(compare(&case, &observed(&case)), Ok(Asking::OutOfBounds));
    let fails = |plant: &dyn Fn(&mut ValueRead), what: &str| {
        let mut wrong = observed(&case);
        plant(text_of(&mut wrong).accepted.as_mut().expect("a value read"));
        assert!(compare(&case, &wrong).is_err(), "{what}");
    };
    fails(
        &|value| {
            for answer in &mut value.writes.answers {
                answer.1 = Ok(());
                answer.2 = format!("{BEFORE}/AA");
            }
            for check in &mut value.writes.checks {
                check.1 = true;
            }
        },
        "a spelling out of bounds written",
    );
    fails(&|value| value.without = None, "no format without the bound");
    fails(
        &|value| {
            value.without.as_mut().expect("a format without it").answers[2].2 =
                format!("{BEFORE}/%41A");
        },
        "the format without the bound writes another text",
    );
}

/// A wrong answer put in place of one of the port's answers of a value.
type Planting = dyn Fn(&mut ValueAnswers);

/// The answers of a value case, which a test changes one at a time.
fn value_of(observed: &mut Observed) -> &mut ValueAnswers {
    match observed {
        Observed::Value(_, answers) => answers,
        _ => panic!("no value was written"),
    }
}

/// A reader's own tests of a value case and of the write of a text as given: each wrong in place
/// of the port's answer fails the case.
#[test]
fn each_question_of_a_value_and_of_a_text_as_given_fails_a_wrong_answer() {
    let case = value_case(
        "fragment",
        json!(["a b"]),
        json!({ "max_length": 6 }),
        Answer::Written("/a%20b".into()),
    );
    assert_eq!(compare(&case, &observed(&case)), Ok(Asking::Asked));
    let plantings: [(&str, &Planting); 5] = [
        ("a write", &|value| {
            value.writes.answers[3].2 = format!("{BEFORE}/a b");
        }),
        ("a check", &|value| value.writes.checks[0].1 = false),
        ("the tokens made", &|value| {
            value.made_tokens = vec!["a".into()];
        }),
        ("written read again", &|value| {
            value.again = Some(Said::Accepted(vec!["a".into()]));
        }),
        ("written not read again", &|value| value.again = None),
    ];
    for (what, plant) in plantings {
        let mut wrong = observed(&case);
        plant(value_of(&mut wrong));
        assert!(compare(&case, &wrong).is_err(), "{what}");
    }

    // A text is written as given where it is read, and refused with the read's refusal where it
    // is not.
    let case = text_case("pointer", "a", reason("START", 0), json!({}));
    assert_eq!(compare(&case, &observed(&case)), Ok(Asking::Asked));
    let mut wrong = observed(&case);
    let as_given = text_of(&mut wrong).as_given.as_mut().expect("a write");
    as_given.answers[0] = ("write_str into text", Ok(()), format!("{BEFORE}a"));
    assert!(compare(&case, &wrong).is_err(), "a refused text written");
    let mut wrong = observed(&case);
    text_of(&mut wrong).as_given = None;
    assert!(compare(&case, &wrong).is_err(), "no write of the text");
    let case = text_case("pointer", "/a", accepted(json!(["a"]), "/a"), json!({}));
    assert_eq!(compare(&case, &observed(&case)), Ok(Asking::Asked));
    let mut wrong = observed(&case);
    let as_given = text_of(&mut wrong).as_given.as_mut().expect("a write");
    as_given.answers[1].2 = format!("{BEFORE}/b");
    assert!(compare(&case, &wrong).is_err(), "another text written");
}

/// Every question the reader puts to the port of a case is asked: each read of the text, of its
/// octets and of a slice of it, the plain reads of a case of no option, every write by value and
/// by parts into each sink with its checks, and the write of the text as given. A question left
/// out would leave its answers uncompared.
#[test]
fn every_question_is_asked_of_a_case() {
    let names = |reads: &[(&'static str, Reads)]| reads.iter().map(|(n, _)| *n).collect::<Vec<_>>();
    let slices = ["a slice of bytes"; 7];
    let mut pointer = vec!["bytes"];
    pointer.extend(slices);
    pointer.extend(["text", "owned text"]);
    let mut plain = pointer.clone();
    plain.extend([
        "the plain format, of bytes",
        "the plain format, of a text",
        "a format built with no option",
    ]);
    let writes = [
        "write into text",
        "write into octets",
        "write_parts into text",
        "write_parts into octets",
    ];
    let checks = ["is_writable", "is_writable_parts"];
    let entries = |writes: &Writes| {
        let answers: Vec<&str> = writes.answers.iter().map(|(n, _, _)| *n).collect();
        let checks: Vec<&str> = writes.checks.iter().map(|(n, _)| *n).collect();
        (answers, checks)
    };

    for (format, options) in [
        ("pointer", json!({})),
        ("fragment", json!({ "max_length": 9 })),
    ] {
        let case = text_case(format, "/a", accepted(json!(["a"]), "/a"), options.clone());
        let mut seen = observed(&case);
        let answers = text_of(&mut seen);
        let plain_case = options.as_object().unwrap().is_empty();
        assert_eq!(
            names(&answers.reads),
            if plain_case {
                plain.clone()
            } else {
                pointer.clone()
            },
            "{format}"
        );
        assert_eq!(
            answers.from_str.is_some(),
            plain_case && format == "pointer"
        );
        assert_eq!(answers.plain.is_some(), plain_case);
        let value = answers.accepted.as_ref().expect("a value read");
        assert_eq!(entries(&value.writes), (writes.to_vec(), checks.to_vec()));
        let as_given = answers.as_given.as_ref().expect("a write of the text");
        assert_eq!(
            entries(as_given),
            (
                vec!["write_str into text", "write_str into octets"],
                vec!["is_writable_str"]
            )
        );
    }
    // Octets are read as bytes and as a slice, and are no text to write.
    let case = octets_case("pointer", b"/\xFF", reason("ENCODING", 1));
    let mut seen = observed(&case);
    let answers = text_of(&mut seen);
    let mut octets = vec!["bytes"];
    octets.extend(slices);
    octets.extend([
        "the plain format, of bytes",
        "a format built with no option",
    ]);
    assert_eq!(names(&answers.reads), octets);
    assert!(answers.as_given.is_none() && answers.from_str.is_none());
    // A spelling out of bounds asks the format without the bound too.
    let case = text_case(
        "fragment",
        "/%41%41",
        accepted(json!(["AA"]), "/AA"),
        json!({ "min_length": 7 }),
    );
    let mut seen = observed(&case);
    let value = text_of(&mut seen).accepted.as_ref().expect("a value read");
    let without = value
        .without
        .as_ref()
        .expect("the format without the bound");
    assert_eq!(entries(without), (writes.to_vec(), checks.to_vec()));
    // A value is written by every write, and the text written read again.
    let case = value_case(
        "pointer",
        json!(["a"]),
        json!({}),
        Answer::Written("/a".into()),
    );
    let mut seen = observed(&case);
    let value = value_of(&mut seen);
    assert_eq!(entries(&value.writes), (writes.to_vec(), checks.to_vec()));
    assert!(value.again.is_some());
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
    // A value is written under its options, and one the reader does not know is a fault too.
    let value = |options: Value| {
        judge(&value_case(
            "pointer",
            json!(["a"]),
            options,
            Answer::Written("/a".into()),
        ))
        .map(|_| ())
    };
    assert_eq!(value(json!({ "max_length": 2 })), Ok(()));
    let refusal = value(json!({ "max_length": 2, "x": 1 })).expect_err("a fault");
    assert!(refusal.contains("does not know"), "{refusal}");
}

/// A token is asked of no option, and a case that states one is a fault of the suite, which the
/// reader says and does not pass over.
#[test]
fn a_case_of_a_token_with_options_fails() {
    let token = |options: Value| Case {
        options: options.as_object().expect("an object").clone(),
        ..token_case(
            "0",
            json!({ "after_last": false, "array_index": true, "value": 0 }),
        )
    };
    assert!(judge(&token(json!({}))).is_ok());
    for options in [
        json!({ "max_length": 5 }),
        json!({ "min_length": 0 }),
        json!({ "x": 1 }),
    ] {
        let fault = judge(&token(options)).expect_err("a fault");
        assert!(fault.contains("no option"), "{fault}");
    }
}

/// A member of an answer that the contract does not name is a fault, and not left unread.
#[test]
fn an_unknown_member_of_an_answer_fails() {
    let known = json!({ "after_last": false, "array_index": true, "value": 0 });
    assert!(judge(&token_case("0", known)).is_ok());
    let extra = json!({ "after_last": false, "array_index": true, "value": 0, "extra": true });
    let fault = judge(&token_case("0", extra)).expect_err("a fault");
    assert!(
        fault.contains("extra") && fault.contains("does not name"),
        "{fault}"
    );
    // A value beside a token that is said to be no index is a fault of the case, whatever the
    // port answers.
    let valued = json!({ "after_last": false, "array_index": false, "value": 1 });
    let fault = judge(&token_case("01", valued)).expect_err("a fault");
    assert!(fault.contains("a value of what is no index"), "{fault}");
}

/// A count stands beside a refusal for a length and beside no other, and a value is refused at no
/// index: each other is a fault of the suite.
#[test]
fn a_count_or_an_index_out_of_its_place_is_a_fault() {
    let case = |members: Value| suite::read_case("f", members).map(|_| ());
    let refused = |refused: Value| {
        case(json!({ "id": "f.1", "format": "pointer", "input": "/a", "refused": refused }))
    };
    assert_eq!(
        refused(json!({ "constraint": "max_length", "count": 2 })),
        Ok(())
    );
    let fault = refused(json!({ "constraint": "max_length" })).expect_err("a fault");
    assert!(fault.contains("no `count`"), "{fault}");
    let fault = refused(json!({ "constraint": "unique", "count": 2 })).expect_err("a fault");
    assert!(fault.contains("bounds no length"), "{fault}");
    let fault = refused(json!({ "reason": "START", "index": 0, "count": 2 })).expect_err("a fault");
    assert!(fault.contains("count"), "{fault}");
    let value = |refused: Value| {
        case(json!({ "id": "f.1", "format": "pointer", "value": ["a"], "refused": refused }))
    };
    assert_eq!(value(json!({ "reason": "LONE_SURROGATE" })), Ok(()));
    let fault = value(json!({ "reason": "LONE_SURROGATE", "index": 0 })).expect_err("a fault");
    assert!(fault.contains("at an index"), "{fault}");
}

/// A stated index that is past the end of its text is a fault of the suite, and not an index
/// that clamps.
#[test]
fn an_index_past_the_end_of_its_text_is_a_fault() {
    let case = |index| text_case("pointer", "a~", reason("START", index), json!({}));
    // `a~` is refused at its start, and an index past its two characters is a fault whatever the
    // library says.
    assert!(judge(&case(0)).is_ok());
    let fault = judge(&case(3)).expect_err("a fault");
    assert!(fault.contains("past the end"), "{fault}");
    // An index counts code points, and is held to the text's own length.
    let case = |index| text_case("pointer", "/\u{e9}~", reason("ESCAPE", index), json!({}));
    assert!(judge(&case(2)).is_ok());
    let fault = judge(&case(4)).expect_err("a fault");
    assert!(fault.contains("past the end"), "{fault}");
    let case = |index| octets_case("pointer", b"/\xFF", reason("ENCODING", index));
    assert!(judge(&case(1)).is_ok());
    let fault = judge(&case(3)).expect_err("a fault");
    assert!(fault.contains("past the end"), "{fault}");
}

/// A wrong answer in a case, of each kind, is found by the reader. `ltr8cases.py plant` and
/// `scripts/plant-answers.py` do the same to a copy of the whole suite, which
/// `scripts/test-planted.sh` runs.
#[test]
fn a_wrong_answer_fails() {
    let none = || json!({});
    let constraint = |name: &str| Answer::Constraint(name.into(), None);
    let token = |index: bool, value: Option<u64>, after_last: bool| match value {
        Some(value) => json!({ "after_last": after_last, "array_index": index, "value": value }),
        None => json!({ "after_last": after_last, "array_index": index }),
    };

    // The right answers, so that each wrong one below fails for what it plants.
    for right in [
        text_case("pointer", "a", reason("START", 0), none()),
        text_case("pointer", "/a~2", reason("ESCAPE", 2), none()),
        text_case("pointer", "/\u{e9}~2", reason("ESCAPE", 2), none()),
        text_case("fragment", "/a%4", reason("PERCENT", 2), none()),
        text_case("fragment", "/a b", reason("CHARACTER", 2), none()),
        octets_case("pointer", b"/a\xFF", reason("ENCODING", 2)),
        text_case("pointer", "/a~0", accepted(json!(["a~"]), "/a~0"), none()),
        text_case(
            "fragment",
            "/a~1b",
            accepted(json!(["a/b"]), "/a~1b"),
            none(),
        ),
        text_case(
            "fragment",
            "/a%2fb",
            accepted(json!(["a", "b"]), "/a/b"),
            none(),
        ),
        text_case(
            "pointer",
            "/ab",
            length("max_length", 3),
            json!({ "max_length": 2 }),
        ),
        text_case(
            "fragment",
            "/%C3%A9",
            length("max_length", 7),
            json!({ "max_length": 6 }),
        ),
        text_case(
            "pointer",
            "/ab",
            Answer::Options,
            json!({ "min_length": 3, "max_length": 2 }),
        ),
        value_case(
            "pointer",
            json!(["a/b"]),
            none(),
            Answer::Written("/a~1b".into()),
        ),
        value_case(
            "fragment",
            json!(["\u{e9}"]),
            none(),
            Answer::Written("/%C3%A9".into()),
        ),
        // Version 3's: a value written under its own options, and refused for a length with its
        // count; and a spelling out of bounds, whose write is refused for the length its text
        // keeps.
        value_case(
            "pointer",
            json!(["a~"]),
            json!({ "max_length": 3 }),
            length("max_length", 4),
        ),
        value_case(
            "fragment",
            json!(["\u{e9}"]),
            json!({ "min_length": 8 }),
            length("min_length", 7),
        ),
        value_case(
            "pointer",
            json!(["a~"]),
            json!({ "max_length": 4 }),
            Answer::Written("/a~0".into()),
        ),
        text_case(
            "fragment",
            "/%41%41",
            accepted(json!(["AA"]), "/AA"),
            json!({ "min_length": 7 }),
        ),
        token_case("0", token(true, Some(0), false)),
        token_case("-", token(false, None, true)),
        token_case("01", token(false, None, false)),
    ] {
        assert!(
            judge(&right).is_ok(),
            "{:?} {:?}",
            right.format,
            right.asked
        );
    }

    // The reason, the index, the constraint, the count, the tokens, the written text, the
    // verdict, and the members of a token.
    let wrong = [
        text_case("pointer", "a", reason("ESCAPE", 0), none()),
        text_case("pointer", "a", reason("START", 1), none()),
        text_case("pointer", "/a~2", reason("ESCAPE", 3), none()),
        text_case("pointer", "/\u{e9}~2", reason("ESCAPE", 3), none()),
        text_case("fragment", "/a%4", reason("PERCENT", 3), none()),
        text_case("fragment", "/a%4", reason("CHARACTER", 2), none()),
        octets_case("pointer", b"/a\xFF", reason("ENCODING", 1)),
        octets_case("pointer", b"/a\xFF", reason("START", 2)),
        text_case("pointer", "/a~0", accepted(json!(["a"]), "/a~0"), none()),
        text_case("pointer", "/a~0", accepted(json!(["a~"]), "/a~1"), none()),
        text_case(
            "pointer",
            "/a~0",
            Answer::Accepted(json!(["a~"]), None),
            none(),
        ),
        text_case(
            "fragment",
            "/a%2Fb",
            accepted(json!(["a", "b"]), "/a~1b"),
            none(),
        ),
        text_case(
            "fragment",
            "/a~1b",
            accepted(json!(["a", "b"]), "/a~1b"),
            none(),
        ),
        text_case(
            "fragment",
            "/a%2fb",
            accepted(json!(["a", "b"]), "/a%2fb"),
            none(),
        ),
        text_case("pointer", "/ab", Answer::Options, none()),
        text_case("pointer", "a", accepted(json!([]), ""), none()),
        text_case(
            "pointer",
            "/ab",
            length("min_length", 3),
            json!({ "max_length": 2 }),
        ),
        text_case(
            "pointer",
            "/ab",
            length("max_length", 2),
            json!({ "max_length": 2 }),
        ),
        text_case(
            "pointer",
            "/ab",
            constraint("max_length"),
            json!({ "max_length": 2 }),
        ),
        text_case(
            "pointer",
            "/ab",
            length("max_length", 3),
            json!({ "max_length": 3 }),
        ),
        text_case(
            "fragment",
            "/%C3%A9",
            length("max_length", 4),
            json!({ "max_length": 6 }),
        ),
        text_case(
            "pointer",
            "/ab",
            Answer::Options,
            json!({ "max_length": 2 }),
        ),
        value_case(
            "pointer",
            json!(["a/b"]),
            none(),
            Answer::Written("/a/b".into()),
        ),
        value_case(
            "fragment",
            json!(["\u{e9}"]),
            none(),
            Answer::Written("/%c3%a9".into()),
        ),
        // Version 3's, each wrong in one part.
        value_case(
            "pointer",
            json!(["a~"]),
            json!({ "max_length": 3 }),
            length("max_length", 3),
        ),
        value_case(
            "pointer",
            json!(["a~"]),
            json!({ "max_length": 3 }),
            length("min_length", 4),
        ),
        value_case(
            "pointer",
            json!(["a~"]),
            json!({ "max_length": 3 }),
            Answer::Written("/a~0".into()),
        ),
        value_case(
            "fragment",
            json!(["\u{e9}"]),
            json!({ "min_length": 8 }),
            length("min_length", 2),
        ),
        value_case(
            "pointer",
            json!(["a~"]),
            json!({ "max_length": 4 }),
            length("max_length", 4),
        ),
        value_case(
            "pointer",
            json!(["a"]),
            none(),
            Answer::Reason("LONE_SURROGATE".into(), None),
        ),
        text_case(
            "fragment",
            "/%41%41",
            accepted(json!(["AA"]), "/%41A"),
            json!({ "min_length": 7 }),
        ),
        text_case(
            "fragment",
            "/%41%41",
            accepted(json!(["AB"]), "/AB"),
            json!({ "min_length": 7 }),
        ),
        token_case("0", token(false, Some(0), false)),
        token_case("0", token(true, Some(1), false)),
        token_case("0", token(true, None, false)),
        token_case("0", token(true, Some(0), true)),
        token_case("a", token(true, None, false)),
        token_case("-", token(false, None, false)),
        token_case("01", token(false, Some(1), false)),
    ];
    for case in wrong {
        assert!(judge(&case).is_err(), "{:?} {:?}", case.format, case.asked);
    }
}

fn judge(case: &Case) -> Result<Asking, String> {
    compare(case, &observe(case)?)
}

/// Everything the port answers of a case, gathered before any is compared.
#[allow(clippy::large_enum_variant)] // made once a case, and dropped
enum Observed {
    /// A token's questions: whether it is an array index, its value, and whether it is `-`.
    Token(bool, Option<u64>, bool),
    /// The options, which make no format.
    NoFormat(Made),
    /// The options, which make a format, of a case that asks nothing else.
    Options,
    Text(JsonPointerFormat, TextAnswers),
    Value(JsonPointerFormat, ValueAnswers),
}

/// What the port answers of a text or of octets.
struct TextAnswers {
    /// Each way the text is given, and what every read of the format answers of it.
    reads: Vec<(&'static str, Reads)>,
    /// `FromStr`, of a text of a case of no option and of the pointer's form.
    from_str: Option<Said>,
    /// Of a case of no option: the format the case's form names, which a plain read uses.
    plain: Option<Plain>,
    /// What the pointer read answers, where the read accepts.
    accepted: Option<ValueRead>,
    /// The write of the text as given, of a text and not of octets.
    as_given: Option<Writes>,
}

/// The plain formats of a form: the constant that names it, the format built with no option,
/// and `Default`, which is the pointer's.
struct Plain {
    named: JsonPointerFormat,
    built: Result<JsonPointerFormat, String>,
    default: Option<JsonPointerFormat>,
}

/// The plain formats of a form as the port gives them, which a test plants wrong.
fn plain_of(fragment: bool) -> Plain {
    let (named, built) = if fragment {
        (
            JsonPointerFormat::FRAGMENT,
            JsonPointerFormat::builder().form(Form::Fragment).build(),
        )
    } else {
        (
            JsonPointerFormat::STANDARD,
            JsonPointerFormat::builder().build(),
        )
    };
    Plain {
        named,
        built: built.map_err(|error| error.to_string()),
        default: (!fragment).then(JsonPointerFormat::default),
    }
}

/// What every read of a format answered of one text.
#[derive(Debug, Clone)]
struct Reads {
    read: Said,
    /// `try_read`, by its tokens.
    quiet: Option<Vec<String>>,
    valid: bool,
    /// `read_str`: whether it answered the very text given, borrowed, or its refusal.
    given: Result<bool, Refused>,
    quiet_given: Option<bool>,
    /// `read_value` gathering the tokens, and `try_read_value` counting them.
    folded: Result<Vec<String>, Refused>,
    quiet_folded: Option<usize>,
}

/// What the pointer read of an accepted text answers.
struct ValueRead {
    /// The pointer's own text in the case's form, `as_str()` or `to_fragment()`, held to no length.
    own: String,
    /// `Display`, which is `as_str()`.
    shown: String,
    /// Every write of the case's format, given the pointer read and its tokens.
    writes: Writes,
    /// Of a spelling out of bounds whose bound the case sets: every write of the format made with
    /// the case's options but that one.
    without: Option<Writes>,
    /// `written`, read again by the case's form under its `max_length` and no `min_length`.
    again: Said,
    structure: Structure,
}

/// What the pointer read and the pointer made of the case's tokens answer of each other.
struct Structure {
    /// The tokens of the pointer made of the tokens `accepted` states.
    made_tokens: Vec<String>,
    /// Whether that pointer is the pointer read, and has its hash.
    made_is_read: bool,
    same_hash: bool,
    /// The text of the pointer read, and of its parent, where it has one.
    text: String,
    parent: Option<String>,
    /// The text of the pointer of all the tokens but the last, where there is one.
    rest: String,
    /// Whether the parent's child with the last token is the pointer read.
    child_is_pointer: bool,
    /// The text of `JsonPointer::default()` and of the pointer of no tokens.
    empty: [String; 2],
}

/// What the port answers of a value to write.
struct ValueAnswers {
    writes: Writes,
    /// The tokens of the pointer made of the value's.
    made_tokens: Vec<String>,
    /// `written`, read again by the case's format, of a case that writes.
    again: Option<Said>,
}

/// Gathers every answer the port gives of the case.
fn observe(case: &Case) -> Result<Observed, String> {
    let fragment = match case.format.as_str() {
        "array-index" => return observe_token(case),
        "pointer" => false,
        "fragment" => true,
        other => {
            return Err(format!(
                "is of the format {other}, which this reader does not know"
            ));
        }
    };
    let format = match make(fragment, &case.options)? {
        Made::Format(format) => format,
        other => return Ok(Observed::NoFormat(other)),
    };
    Ok(match &case.asked {
        Asked::Options => Observed::Options,
        Asked::Text(text) => Observed::Text(
            format,
            observe_text(case, format, fragment, text.as_bytes(), Some(text))?,
        ),
        Asked::Octets(octets) => {
            Observed::Text(format, observe_text(case, format, fragment, octets, None)?)
        }
        Asked::Value(value) => {
            let tokens = strings(value)?;
            let pointer = JsonPointer::from_tokens(&tokens);
            let again = match &case.answer {
                Answer::Written(written) => Some(ask(&format, written).read),
                _ => None,
            };
            Observed::Value(
                format,
                ValueAnswers {
                    writes: writes_of(&format, &pointer, &tokens),
                    made_tokens: pointer.tokens().map(|t| t.into_owned()).collect(),
                    again,
                },
            )
        }
        Asked::LoneSurrogates | Asked::LoneValue => {
            return Err("holds a lone surrogate, which no str of Rust's holds".into());
        }
    })
}

fn observe_token(case: &Case) -> Result<Observed, String> {
    if !case.options.is_empty() {
        return Err("is a question of a token, which has no option".into());
    }
    let Asked::Text(token) = &case.asked else {
        return Err("is no question of a token".into());
    };
    Ok(Observed::Token(
        is_array_index(token),
        array_index(token),
        is_after_last(token),
    ))
}

fn observe_text(
    case: &Case,
    format: JsonPointerFormat,
    fragment: bool,
    text: &[u8],
    units: Option<&str>,
) -> Result<TextAnswers, String> {
    // The same text inside a larger one, read from a slice of it, as if it were all there is.
    // What stands before and after changes no answer, and an index counts from the slice.
    let mut reads = vec![("bytes", ask(&format, text))];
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
        larger.extend(text);
        larger.extend(after.as_bytes());
        let slice = &larger[before.len()..before.len() + text.len()];
        reads.push(("a slice of bytes", ask(&format, slice)));
    }
    if let Some(text) = units {
        reads.push(("text", ask(&format, text)));
        reads.push(("owned text", ask(&format, &text.to_owned())));
    }
    let named = if fragment {
        JsonPointerFormat::FRAGMENT
    } else {
        JsonPointerFormat::STANDARD
    };
    let (mut from_str, mut plain) = (None, None);
    if case.options.is_empty() {
        reads.push(("the plain format, of bytes", ask(&named, text)));
        if let Some(text) = units {
            reads.push(("the plain format, of a text", ask(&named, text)));
            if !fragment {
                from_str = Some(said_of(text.parse::<JsonPointer>()));
            }
        }
        let built = if fragment {
            JsonPointerFormat::builder().form(Form::Fragment).build()
        } else {
            JsonPointerFormat::builder().build()
        }
        .map_err(|error| error.to_string());
        if let Ok(built) = &built {
            reads.push(("a format built with no option", ask(built, text)));
        }
        plain = Some(Plain {
            named,
            built,
            default: (!fragment).then(JsonPointerFormat::default),
        });
    }
    let accepted = match (format.read(text), &case.answer) {
        (Ok(pointer), Answer::Accepted(tokens, Some(written))) => Some(observe_value_read(
            case,
            &format,
            fragment,
            &pointer,
            &strings(tokens)?,
            written,
        )?),
        _ => None,
    };
    let as_given = units.map(|text| write_str_of(&format, text));
    Ok(TextAnswers {
        reads,
        from_str,
        plain,
        accepted,
        as_given,
    })
}

fn observe_value_read(
    case: &Case,
    format: &JsonPointerFormat,
    fragment: bool,
    pointer: &JsonPointer,
    tokens: &[String],
    written: &str,
) -> Result<ValueRead, String> {
    let read_tokens: Vec<String> = pointer.tokens().map(|t| t.into_owned()).collect();
    let without = match spelling_out_of_bounds(format, written) {
        Some((_, option)) if case.options.contains_key(option) => {
            let mut others = case.options.clone();
            others.remove(option);
            let Made::Format(without) = make(fragment, &others)? else {
                return Err(format!("the options but {option} make no format"));
            };
            Some(writes_of(&without, pointer, &read_tokens))
        }
        _ => None,
    };
    let mut builder = if fragment {
        JsonPointerFormat::builder().form(Form::Fragment)
    } else {
        JsonPointerFormat::builder()
    };
    if let Some(max) = case.options.get("max_length") {
        builder = builder.max_length(max.as_u64().ok_or("max_length is no u64")?);
    }
    let again = ask(&builder.build().map_err(|e| e.to_string())?, written).read;
    let made = JsonPointer::from_tokens(tokens);
    let (parent, rest, child_is_pointer) = match tokens.split_last() {
        Some((last, rest)) => {
            let parent = pointer.parent();
            let child = parent.as_ref().is_some_and(|p| p.child(last) == *pointer);
            (
                parent.map(|p| p.as_str().to_owned()),
                JsonPointer::from_tokens(rest).as_str().to_owned(),
                child,
            )
        }
        None => (
            pointer.parent().map(|p| p.as_str().to_owned()),
            String::new(),
            false,
        ),
    };
    Ok(ValueRead {
        own: if fragment {
            pointer.to_fragment()
        } else {
            pointer.as_str().to_owned()
        },
        shown: pointer.to_string(),
        writes: writes_of(format, pointer, &read_tokens),
        without,
        again,
        structure: Structure {
            made_tokens: made.tokens().map(|t| t.into_owned()).collect(),
            made_is_read: made == *pointer,
            same_hash: hash_of(&made) == hash_of(pointer),
            text: pointer.as_str().to_owned(),
            parent,
            rest,
            child_is_pointer,
            empty: [
                JsonPointer::default().as_str().to_owned(),
                JsonPointer::from_tokens(Vec::<&str>::new())
                    .as_str()
                    .to_owned(),
            ],
        },
    })
}

/// Compares every answer the port gave of the case with the case.
fn compare(case: &Case, observed: &Observed) -> Result<Asking, String> {
    let fragment = case.format == "fragment";
    let format = match (observed, &case.answer) {
        (Observed::Token(index, value, after_last), _) => {
            return compare_token(case, *index, *value, *after_last);
        }
        (Observed::NoFormat(Made::Refused), Answer::Options) => return Ok(Asking::Asked),
        (Observed::NoFormat(Made::Unspeakable), Answer::Options) => {
            return Ok(Asking::Unspeakable);
        }
        (Observed::NoFormat(_), _) => return Err("the options are refused".into()),
        (_, Answer::Options) => return Err("the options are not refused".into()),
        (Observed::Options, _) => return Err("asks nothing".into()),
        (Observed::Text(format, _) | Observed::Value(format, _), _) => format,
    };
    match observed {
        Observed::Value(_, answers) => compare_value(case, fragment, answers),
        Observed::Text(_, answers) => compare_text(case, format, fragment, answers),
        _ => Err("asks nothing".into()),
    }
}

/// The reads, each of every way the text is given, then the questions of the pointer read, then
/// the write of the text as given.
fn compare_text(
    case: &Case,
    format: &JsonPointerFormat,
    fragment: bool,
    answers: &TextAnswers,
) -> Result<Asking, String> {
    let (text, units): (&[u8], Option<&str>) = match &case.asked {
        Asked::Text(text) => (text.as_bytes(), Some(text)),
        Asked::Octets(octets) => (octets, None),
        _ => return Err("asks nothing".into()),
    };
    let expected = match &case.answer {
        Answer::Accepted(tokens, _) => Said::Accepted(strings(tokens)?),
        Answer::Reason(reason, index) => {
            let Some(index) = index else {
                return Err(format!("states {reason} with no index, which a read has"));
            };
            Said::Refused(Refused {
                kind: Kind::Syntax,
                name: reason_named(reason, fragment)?,
                index: Some(byte_index(units, text, *index)?),
                count: None,
                bound: None,
            })
        }
        Answer::Constraint(constraint, count) => Said::Refused(Refused {
            kind: Kind::Constraint,
            name: constraint_named(constraint)?,
            index: None,
            count: *count,
            bound: Some(bound_by_rule(fragment, &case.options, constraint)?),
        }),
        Answer::Options | Answer::Written(_) => return Err("states no answer to a read".into()),
    };
    for (entry, reads) in &answers.reads {
        if let Some(difference) = reads_disagree(reads) {
            return Err(format!("{entry}: {difference}"));
        }
        if let Some(difference) = read_differs(&expected, &reads.read) {
            return Err(format!("{entry}: {difference}"));
        }
    }
    if let Some(said) = &answers.from_str {
        if let Some(difference) = read_differs(&expected, said) {
            return Err(format!("from_str: {difference}"));
        }
    }
    if let Some(plain) = &answers.plain {
        if plain.built.as_ref() != Ok(&plain.named) || plain.named != *format {
            return Err("a format of no option is not the plain format of its form".into());
        }
        if plain
            .default
            .is_some_and(|default| default != JsonPointerFormat::STANDARD || plain.named != default)
        {
            return Err("the default format is not the plain format of a pointer".into());
        }
    }
    let mut asking = Asking::Asked;
    if let (Answer::Accepted(_, written), Said::Accepted(tokens)) = (&case.answer, &expected) {
        let written = written.as_deref().ok_or("states no written text")?;
        let value = answers
            .accepted
            .as_ref()
            .ok_or("no pointer read of an accepted text")?;
        if compare_value_read(case, format, tokens, written, value)? {
            asking = Asking::OutOfBounds;
        }
    }
    // A text is written as given where it is read, and refused with the read's refusal where it
    // is not. Octets are no text to write.
    if let Some(given) = units {
        let wanted = match &expected {
            Said::Accepted(_) => Wanted::Written(given.to_owned()),
            Said::Refused(refused) => Wanted::Refused(refused.clone()),
        };
        let writes = answers
            .as_given
            .as_ref()
            .ok_or("no write of the text as given")?;
        if let Some(difference) = writes_differ(&wanted, writes) {
            return Err(format!("the write of the text as given: {difference}"));
        }
    }
    Ok(asking)
}

/// The questions that every accepted case asks of the pointer read: every write of the case's
/// format writes `written`, but where `written` breaks a length that the text read keeps, each
/// refuses for that length, and where the case sets it the format made without it writes
/// `written`; `written` reads again as the pointer; and the pointer made of the case's tokens is
/// the pointer read, with its parent and its child. Answers whether the case is a spelling out of
/// bounds.
fn compare_value_read(
    case: &Case,
    format: &JsonPointerFormat,
    tokens: &[String],
    written: &str,
    value: &ValueRead,
) -> Result<bool, String> {
    // The pointer's own text is held to no length, and is the case's text written.
    if value.own != written {
        return Err(format!(
            "the pointer's own text is {}, and the case writes {written}",
            value.own
        ));
    }
    if value.shown != value.structure.text {
        return Err(format!("Display wrote {}", value.shown));
    }
    let out_of_bounds = spelling_out_of_bounds(format, written);
    match &out_of_bounds {
        None => {
            if let Some(difference) = writes_differ(&Wanted::Written(written.into()), &value.writes)
            {
                return Err(difference);
            }
        }
        Some((refused, option)) => {
            let wanted = Wanted::Refused(refused.clone());
            if let Some(difference) = writes_differ(&wanted, &value.writes) {
                return Err(format!("a spelling out of bounds: {difference}"));
            }
            // A bound that the case sets is lifted, and the format without it writes the text.
            // One of the default has no figure to lift it to, and the refused write is all.
            if case.options.contains_key(*option) {
                let without = value
                    .without
                    .as_ref()
                    .ok_or(format!("no format without {option}"))?;
                let wanted = Wanted::Written(written.into());
                if let Some(difference) = writes_differ(&wanted, without) {
                    return Err(format!("the format without {option}: {difference}"));
                }
            }
        }
    }
    if let Some(difference) = read_differs(&Said::Accepted(tokens.to_vec()), &value.again) {
        return Err(format!("the text written, read again: {difference}"));
    }
    let structure = &value.structure;
    if structure.made_tokens != tokens {
        return Err("the pointer made of the tokens gives others".into());
    }
    if !structure.made_is_read || !structure.same_hash {
        return Err("the pointer made of the tokens is not the pointer read".into());
    }
    if tokens.is_empty() {
        if structure.parent.is_some() || !structure.text.is_empty() {
            return Err("the pointer of no token has a parent or a text".into());
        }
    } else {
        if structure.parent.as_ref() != Some(&structure.rest) {
            return Err("the parent is not the pointer of all the tokens but the last".into());
        }
        if !structure.child_is_pointer {
            return Err("the parent's child with the last token is not the pointer".into());
        }
    }
    if structure.empty.iter().any(|text| !text.is_empty()) {
        return Err("the pointer of no tokens has a text".into());
    }
    Ok(out_of_bounds.is_some())
}

/// A value of tokens, written through every write of the case's format: each writes `written` and
/// reads it back as the tokens, or each refuses as the case says.
fn compare_value(case: &Case, fragment: bool, answers: &ValueAnswers) -> Result<Asking, String> {
    let Asked::Value(value) = &case.asked else {
        return Err("asks no value".into());
    };
    let tokens = strings(value)?;
    let wanted = match &case.answer {
        Answer::Written(written) => Wanted::Written(written.clone()),
        Answer::Reason(reason, _) => {
            // A writer's reason is given with the refusal of a value that cannot be written, a
            // reason of a read with the read's kind of refusal, and no index is compared.
            let (kind, name) = match WRITER_REASONS.iter().find(|known| **known == reason) {
                Some(known) => (Kind::Unwritable, *known),
                None => (Kind::Syntax, reason_named(reason, fragment)?),
            };
            Wanted::Refused(Refused {
                kind,
                name,
                index: None,
                count: None,
                bound: None,
            })
        }
        Answer::Constraint(constraint, count) => Wanted::Refused(Refused {
            kind: Kind::Constraint,
            name: constraint_named(constraint)?,
            index: None,
            count: *count,
            bound: Some(bound_by_rule(fragment, &case.options, constraint)?),
        }),
        _ => return Err("states no answer to a write".into()),
    };
    if let Some(difference) = writes_differ(&wanted, &answers.writes) {
        return Err(difference);
    }
    if answers.made_tokens != tokens {
        return Err("the pointer made gives other tokens".into());
    }
    if let Answer::Written(_) = &case.answer {
        let again = answers
            .again
            .as_ref()
            .ok_or("the text written is not read again")?;
        if let Some(difference) = read_differs(&Said::Accepted(tokens), again) {
            return Err(format!("the text written, read again: {difference}"));
        }
    }
    Ok(Asking::Asked)
}

/// The answers of an `array-index` case, which are of a token alone.
fn compare_token(
    case: &Case,
    is_index: bool,
    value: Option<u64>,
    after_last: bool,
) -> Result<Asking, String> {
    let Answer::Accepted(Value::Object(accepted), None) = &case.answer else {
        return Err("is no question of a token".into());
    };
    if let Some(unknown) = accepted
        .keys()
        .find(|key| !matches!(key.as_str(), "array_index" | "value" | "after_last"))
    {
        return Err(format!(
            "states the member {unknown}, which the contract does not name"
        ));
    }
    let member = |name: &str| accepted.get(name).ok_or(format!("states no {name}"));
    let stated_index = member("array_index")?
        .as_bool()
        .ok_or("array_index is no boolean")?;
    let stated_after_last = member("after_last")?
        .as_bool()
        .ok_or("after_last is no boolean")?;
    let stated_value = accepted
        .get("value")
        .map(|v| v.as_u64().ok_or("value is no integer"))
        .transpose()?;
    if stated_value.is_some() && !stated_index {
        return Err("states a value of what is no index".into());
    }
    if is_index != stated_index {
        return Err(format!("is_array_index answered {is_index}"));
    }
    if after_last != stated_after_last {
        return Err(format!("is_after_last answered {after_last}"));
    }
    if value != stated_value {
        return Err(format!("array_index answered {value:?}"));
    }
    Ok(Asking::Asked)
}

fn hash_of(pointer: &JsonPointer) -> u64 {
    use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
    BuildHasherDefault::<DefaultHasher>::default().hash_one(pointer)
}

/// The refusal that a write of a pointer whose text is `written` gives, where `written` breaks a
/// length the format holds, and the option of that length, with the code points of `written` as
/// its count: `min_length` is judged first.
fn spelling_out_of_bounds(
    format: &JsonPointerFormat,
    written: &str,
) -> Option<(Refused, &'static str)> {
    let count = u64::try_from(written.chars().count()).expect("a count");
    let length = |name: &'static str, bound: u64| {
        let refused = Refused {
            kind: Kind::Constraint,
            name,
            index: None,
            count: Some(count),
            bound: Some(bound),
        };
        Some((refused, name))
    };
    if count < format.min_length() {
        return length("min_length", format.min_length());
    }
    if count > format.max_length() {
        return length("max_length", format.max_length());
    }
    None
}

/// The bound that a refusal for a length carries, by the contract's rule: the option as the case
/// sets it, or its default.
fn bound_by_rule(
    fragment: bool,
    options: &Map<String, Value>,
    constraint: &str,
) -> Result<u64, String> {
    let set = options.get(constraint).and_then(Value::as_u64);
    match constraint {
        "min_length" => Ok(set.unwrap_or(0)),
        "max_length" => Ok(set.unwrap_or(if fragment { 8192 } else { 1024 })),
        other => Err(format!("is refused for {other}, which bounds no length")),
    }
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
    let mut unspeakable = false;
    for (name, value) in options {
        if !matches!(name.as_str(), "min_length" | "max_length") {
            return Err(format!(
                "has the option {name}, which this reader does not know"
            ));
        }
        let number = value.as_i64().ok_or(format!("{name} is no whole number"))?;
        // A number below 0 cannot be given: the port is not asked it, and so refuses it.
        let Ok(number) = u64::try_from(number) else {
            unspeakable = true;
            continue;
        };
        builder = match name.as_str() {
            "min_length" => builder.min_length(number),
            _ => builder.max_length(number),
        };
    }
    if unspeakable {
        return Ok(Made::Unspeakable);
    }
    Ok(builder.build().map_or(Made::Refused, Made::Format))
}

/// Asks every read of the format: the read, the read of the text as given, the fold, each quiet
/// form and the check. [`reads_disagree`] holds them to agree.
fn ask<T: AsRef<[u8]> + ?Sized>(format: &JsonPointerFormat, text: &T) -> Reads {
    let gathered = |result: Result<Vec<String>, JsonPointerParserError>| {
        result.map_err(|error| refused_of(&error))
    };
    Reads {
        read: said_of(format.read(text)),
        quiet: format
            .try_read(text)
            .map(|pointer| pointer.tokens().map(|t| t.into_owned()).collect()),
        valid: format.is_valid(text),
        given: format
            .read_str(text)
            .map(|given| core::ptr::eq(given.as_bytes(), text.as_ref()))
            .map_err(|error| refused_of(&error)),
        quiet_given: format
            .try_read_str(text)
            .map(|given| core::ptr::eq(given.as_bytes(), text.as_ref())),
        folded: gathered(format.read_value(text, Vec::new(), |mut tokens, token| {
            tokens.push(token.to_owned());
            tokens
        })),
        quiet_folded: format.try_read_value(text, 0_usize, |count, _| count + 1),
    }
}

/// Where the reads of one text disagree with `read`, whose answer is the port's.
fn reads_disagree(reads: &Reads) -> Option<String> {
    let fault = |what: &str| {
        Some(format!(
            "{what} disagrees with read, which answered {:?}",
            reads.read
        ))
    };
    match &reads.read {
        Said::Accepted(tokens) => {
            if reads.quiet.as_ref() != Some(tokens) {
                return fault("try_read");
            }
            if !reads.valid {
                return fault("is_valid");
            }
            // `read_str` answers the very text given, borrowed.
            if reads.given != Ok(true) {
                return fault("read_str");
            }
            if reads.quiet_given != Some(true) {
                return fault("try_read_str");
            }
            // The fold is handed each token once, in order.
            if reads.folded.as_ref() != Ok(tokens) {
                return fault("read_value");
            }
            if reads.quiet_folded != Some(tokens.len()) {
                return fault("try_read_value");
            }
        }
        Said::Refused(refused) => {
            if reads.quiet.is_some() {
                return fault("try_read");
            }
            if reads.valid {
                return fault("is_valid");
            }
            if reads.given.as_ref().err() != Some(refused) {
                return fault("read_str");
            }
            if reads.quiet_given.is_some() {
                return fault("try_read_str");
            }
            if reads.folded.as_ref().err() != Some(refused) {
                return fault("read_value");
            }
            if reads.quiet_folded.is_some() {
                return fault("try_read_value");
            }
        }
    }
    None
}

/// What a write is to answer: a text, or a refusal.
#[derive(Debug)]
enum Wanted {
    Written(String),
    Refused(Refused),
}

/// What sinks held before a write, so that what a write appended is told from it.
const BEFORE: &str = "before ";

/// What each write of a value or a text answered, with the sink after it, which held [`BEFORE`];
/// and what each check of the write answered.
#[derive(Debug, Default)]
struct Writes {
    answers: Vec<(&'static str, Result<(), Refused>, String)>,
    checks: Vec<(&'static str, bool)>,
}

/// Every write of a pointer, by value and by its tokens, into a `String` and a `Vec<u8>` that each
/// hold [`BEFORE`] already, and `is_writable` and `is_writable_parts`.
fn writes_of<P: AsRef<str>>(
    format: &JsonPointerFormat,
    pointer: &JsonPointer,
    tokens: &[P],
) -> Writes {
    let mut writes = Writes::default();
    macro_rules! into_both {
        ($entry:literal, $write:expr) => {{
            let mut text = String::from(BEFORE);
            let answer = $write(&mut text).map_err(|e| refused_of(&e));
            writes
                .answers
                .push((concat!($entry, " into text"), answer, text));
            let mut octets = BEFORE.as_bytes().to_vec();
            let answer = $write(&mut octets).map_err(|e| refused_of(&e));
            let octets = String::from_utf8(octets).expect("UTF-8");
            writes
                .answers
                .push((concat!($entry, " into octets"), answer, octets));
        }};
    }
    into_both!("write", |sink| format.write(sink, pointer));
    into_both!("write_parts", |sink| format.write_parts(sink, tokens));
    writes
        .checks
        .push(("is_writable", format.is_writable(pointer)));
    writes
        .checks
        .push(("is_writable_parts", format.is_writable_parts(tokens)));
    writes
}

/// The write of a text as given, into a `String` and a `Vec<u8>` that each hold [`BEFORE`]
/// already, and `is_writable_str`.
fn write_str_of(format: &JsonPointerFormat, text: &str) -> Writes {
    let mut writes = Writes::default();
    let mut sink = String::from(BEFORE);
    let answer = format.write_str(&mut sink, text);
    let answer = answer.map_err(|e| refused_of(&e));
    writes.answers.push(("write_str into text", answer, sink));
    let mut octets = BEFORE.as_bytes().to_vec();
    let answer = format.write_str(&mut octets, text);
    let answer = answer.map_err(|e| refused_of(&e));
    let octets = String::from_utf8(octets).expect("UTF-8");
    writes
        .answers
        .push(("write_str into octets", answer, octets));
    writes
        .checks
        .push(("is_writable_str", format.is_writable_str(text)));
    writes
}

/// Where a refusal answered differs from the one expected, each part compared alone: its kind, its
/// reason or constraint, its index where one is expected, its count, and its bound.
fn refusal_differs(expected: &Refused, answered: &Refused) -> Option<String> {
    let what = format!("refused {answered:?}, where the case refuses {expected:?}");
    if answered.kind != expected.kind {
        return Some(format!("the kind: {what}"));
    }
    if answered.name != expected.name {
        return Some(format!("the reason or constraint: {what}"));
    }
    if expected.index.is_some() && answered.index != expected.index {
        return Some(format!("the index: {what}"));
    }
    // A refusal that is to carry no count carries none, and one that is carries the case's.
    if answered.count != expected.count {
        return Some(format!("the count: {what}"));
    }
    if answered.bound != expected.bound {
        return Some(format!("the bound: {what}"));
    }
    None
}

/// Where a read's answer differs from the case's: the verdict, the tokens read, or the refusal.
fn read_differs(expected: &Said, answered: &Said) -> Option<String> {
    match (expected, answered) {
        (Said::Accepted(expected), Said::Accepted(answered)) => (answered != expected)
            .then(|| format!("the tokens read: {answered:?}, where the case reads {expected:?}")),
        (Said::Refused(expected), Said::Refused(answered)) => refusal_differs(expected, answered),
        (Said::Accepted(expected), Said::Refused(answered)) => Some(format!(
            "the verdict: refused {answered:?}, where the case reads {expected:?}"
        )),
        (Said::Refused(expected), Said::Accepted(answered)) => Some(format!(
            "the verdict: read {answered:?}, where the case refuses {expected:?}"
        )),
    }
}

/// Where the writes differ from what is wanted: the verdict, the text written, the refusal, a
/// refused write that appended to its sink, and the check of a write.
fn writes_differ(wanted: &Wanted, writes: &Writes) -> Option<String> {
    for (entry, answer, sink) in &writes.answers {
        let Some(appended) = sink.strip_prefix(BEFORE) else {
            return Some(format!("{entry} changed what its sink held: {sink}"));
        };
        match (wanted, answer) {
            (Wanted::Written(text), Ok(())) if appended == text => {}
            (Wanted::Written(text), Ok(())) => {
                return Some(format!(
                    "the text written: {entry} wrote {appended}, not {text}"
                ));
            }
            (Wanted::Written(text), Err(answered)) => {
                return Some(format!(
                    "the verdict: {entry} refused {answered:?}, where the case writes {text}"
                ));
            }
            (Wanted::Refused(expected), Ok(())) => {
                return Some(format!(
                    "the verdict: {entry} wrote {appended}, where the case refuses {expected:?}"
                ));
            }
            (Wanted::Refused(expected), Err(answered)) => {
                if !appended.is_empty() {
                    return Some(format!("{entry} refused, and appended {appended}"));
                }
                // A write's refusal may name an index into the text it would have written,
                // which no case states.
                let expected = Refused {
                    index: None,
                    ..expected.clone()
                };
                let answered = Refused {
                    index: None,
                    ..answered.clone()
                };
                if let Some(difference) = refusal_differs(&expected, &answered) {
                    return Some(format!("{entry}: {difference}"));
                }
            }
        }
    }
    let written = matches!(wanted, Wanted::Written(_));
    for (entry, check) in &writes.checks {
        if *check != written {
            return Some(format!(
                "the check of a write: {entry} answered {check}, where the case {}",
                if written { "writes" } else { "refuses" }
            ));
        }
    }
    None
}

/// A refusal of the library in the suite's terms, of every kind that a read or a write gives.
fn refused_of(error: &JsonPointerParserError) -> Refused {
    match *error {
        JsonPointerParserError::Syntax { reason, index, .. } => Refused {
            kind: Kind::Syntax,
            name: match reason {
                Reason::Character => "CHARACTER",
                Reason::Percent => "PERCENT",
                Reason::Encoding => "ENCODING",
                Reason::Start => "START",
                Reason::Escape => "ESCAPE",
                other => panic!("{other:?} is no reason of the suite"),
            },
            index: Some(index),
            count: None,
            bound: None,
        },
        JsonPointerParserError::Length {
            constraint,
            count,
            bound,
            ..
        } => Refused {
            kind: Kind::Constraint,
            name: match constraint {
                Constraint::MinLength => "min_length",
                Constraint::MaxLength => "max_length",
                other => panic!("{other:?} is no option of the suite"),
            },
            index: None,
            count: Some(count),
            bound: Some(bound),
        },
        other => panic!("{other:?} is no refusal of the suite"),
    }
}

fn said_of(answer: Result<JsonPointer, JsonPointerParserError>) -> Said {
    match answer {
        Ok(pointer) => Said::Accepted(pointer.tokens().map(|t| t.into_owned()).collect()),
        Err(error) => Said::Refused(refused_of(&error)),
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
