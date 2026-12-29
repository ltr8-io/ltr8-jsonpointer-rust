//! What ltr8-jsonpointer states to the shared reader of case format version 3: its three formats,
//! how each is made from a case's options, every entry point of each, its values both ways, its
//! refusals, and the figures of a run of the hub's suite. This is the one file of the suite's
//! reader that names the library.

use std::str::FromStr;

use ltr8_jsonpointer::{
    BuildError, Constraint, Form, JsonPointer, JsonPointerFormat, JsonPointerParserError, Reason,
    array_index, is_after_last, is_array_index,
};
use serde_json::{Value, json};

#[path = "counts.rs"]
mod counts;

use crate::asks;
use crate::reader::adapter::{
    Adapter, Handed, Kind, Listing, Made, MadeRefusal, Member, Options, Pin, PortError, Refusal,
    Said, Section, Sure, Unstated, WriteEntry, WriteText, any_shape, integer_shape,
};
use crate::reader::json::Json;
use crate::reader::judge::{Asks, Format};

// Each format's `STANDARD` is a `const` item, which these compile only where it is.
const _: JsonPointerFormat = JsonPointerFormat::STANDARD;
const _: JsonPointerFormat = JsonPointerFormat::FRAGMENT;

/// The adapter of the port.
pub fn adapter() -> Adapter {
    Adapter {
        hub: "ltr8-jsonpointer",
        source: &["src"],
        crate_name: "ltr8_jsonpointer",
        variable: "LTR8_HUB_JSONPOINTER",
        pin: Pin {
            script: "scripts/fetch-references.sh",
            name: "HUB_PIN",
        },
        formats: vec![pointer(), fragment(), index()],
        declared: vec![
            (
                "lone_surrogates",
                "a Rust string is UTF-8, which holds no lone surrogate",
            ),
            (
                "LONE_SURROGATE",
                "a token is a str, which holds no lone surrogate, so no value has one to refuse",
            ),
        ],
        own: vec![],
        sections: vec![
            (
                "The formats",
                Section::Nothing(
                    "its table names the three formats, what each reads and writes and the section \
                     of RFC 6901 it rests on, which the reader holds through the listing and each \
                     value it compares",
                ),
            ),
            (
                "The questions every accepted case asks",
                Section::Nothing(
                    "its five questions are asked of every pointer read, by the adapter's fields \
                     of a pointer, which answer another value where the pointer made from its \
                     tokens, its parent, its parent's child or the empty pointer's text disagree; \
                     the write of `written` and its read back are the reader's own",
                ),
            ),
            (
                "The layers, and the refusal given",
                Section::Nothing(
                    "its order of judgement is the cases' answers, the reasons of first-fault \
                     among them",
                ),
            ),
            (
                "The reasons",
                Section::Nothing(
                    "its table is read as a table of names and held to the listing both ways; its \
                     indexes are the cases' answers",
                ),
            ),
            (
                "The choices",
                Section::Nothing(
                    "its table names the cases that rest on a choice outside the families of \
                     choice-, each judged by its stated answer as every case is",
                ),
            ),
            (
                "Disputed cases",
                Section::Nothing(
                    "it names the directory of the cases a port disputes, of which there are \
                     none, and which is no part of the suite",
                ),
            ),
            (
                "The tools",
                Section::Nothing("it states how the hub writes and checks its suite"),
            ),
        ],
        differences: vec![],
        counts: counts::COUNTS,
        untabled: vec![],
        uncased: vec![],
        set_aside: vec![
            (
                "is_array_index",
                "asked by the read of array-index, whose call of array_index it completes with \
                 the member array_index of every case",
            ),
            (
                "is_after_last",
                "asked by the read of array-index, whose call of array_index it completes with \
                 the member after_last of every case",
            ),
        ],
        debug_by_hand: vec![],
        debug_in_macro: vec![],
        port_tests: vec![],
        value_members: vec![(
            "JsonPointer",
            &[
                ("from_tokens", Member::Asked),
                ("tokens", Member::Asked),
                ("parent", Member::Asked),
                ("child", Member::Asked),
                ("as_str", Member::Asked),
                ("to_fragment", Member::Asked),
            ],
        )],
    }
}

fn reason_name(reason: Reason) -> &'static str {
    match reason {
        Reason::Character => "CHARACTER",
        Reason::Percent => "PERCENT",
        Reason::Encoding => "ENCODING",
        Reason::Start => "START",
        Reason::Escape => "ESCAPE",
        _ => "a reason this adapter does not know",
    }
}

fn constraint_name(constraint: Constraint) -> &'static str {
    match constraint {
        Constraint::MinLength => "min_length",
        Constraint::MaxLength => "max_length",
        _ => "a constraint this adapter does not know",
    }
}

impl PortError for JsonPointerParserError {
    fn said(&self) -> Said {
        match *self {
            JsonPointerParserError::Syntax { reason, index, .. } => {
                Said::new(Kind::Syntax, reason_name(reason)).index(index)
            }
            JsonPointerParserError::Length {
                constraint,
                count,
                bound,
                ..
            } => Said::new(Kind::Constraint, constraint_name(constraint))
                .count(Some(count))
                .bound(json!(bound)),
            _ => Said::new(Kind::Syntax, "a refusal this adapter does not know"),
        }
    }
}

/// The refusals of a format of text, each variant with its kind.
fn refusals() -> Vec<Refusal> {
    let row = |kind, variant| Refusal {
        kind,
        type_name: "JsonPointerParserError",
        variant,
        names: &[],
        stands: false,
    };
    vec![row(Kind::Syntax, "Syntax"), row(Kind::Constraint, "Length")]
}

/// The format of a form made from a case's options, or none where one is below 0, which no `u64`
/// of the library's holds.
fn make(form: Form, options: Option<&Options>) -> Made<JsonPointerFormat> {
    let mut b = JsonPointerFormat::builder().form(form);
    for (name, value) in options.into_iter().flatten() {
        let n = value
            .as_i64()
            .unwrap_or_else(|| panic!("{name} is {value}, no integer"));
        let Ok(n) = u64::try_from(n) else {
            return Made::Unstated(Unstated::BelowZero { ty: "u64" });
        };
        match name.as_str() {
            "min_length" => b = b.min_length(n),
            "max_length" => b = b.max_length(n),
            other => panic!("the option {other} is none this adapter knows"),
        }
    }
    match b.build() {
        Ok(format) => Made::Format(format),
        Err(error) => Made::Refused(MadeRefusal::of::<BuildError>(&error)),
    }
}

fn make_pointer(options: Option<&Options>) -> Made<JsonPointerFormat> {
    make(Form::Text, options)
}

fn make_fragment(options: Option<&Options>) -> Made<JsonPointerFormat> {
    make(Form::Fragment, options)
}

/// The pointer of a case's tokens, or why none holds them: a token written as code points holds
/// a lone surrogate, which no `str` holds.
fn pointer_of(value: &Json) -> Result<JsonPointer, &'static str> {
    let tokens = value.as_array().ok_or("the value is no array of tokens")?;
    let tokens: Vec<&str> = tokens
        .iter()
        .map(|t| {
            t.as_str()
                .ok_or("a token of a lone surrogate, which no str holds")
        })
        .collect::<Result<_, _>>()?;
    Ok(JsonPointer::from_tokens(tokens))
}

/// The tokens of a pointer, as the hub states a value. Of every pointer, the README's questions
/// every accepted case asks are asked here too: the pointer made from its tokens is the pointer,
/// the parent of one with a token is the pointer of all its tokens but the last, whose child with
/// the last is the pointer, and the pointer of no token has the empty text and no parent. Where
/// one is not so, the fields are another value, which no case states.
fn pointer_fields(v: &JsonPointer) -> Json {
    let tokens: Vec<String> = v.tokens().map(|t| t.into_owned()).collect();
    let agree = JsonPointer::from_tokens(&tokens) == *v
        && match tokens.split_last() {
            Some((last, before)) => v.parent().is_some_and(|parent| {
                parent == JsonPointer::from_tokens(before) && parent.child(last) == *v
            }),
            None => v.as_str().is_empty() && v.parent().is_none(),
        };
    if agree {
        json!(tokens)
    } else {
        json!("a pointer whose parent, child or tokens disagree with it")
    }
}

/// The tokens a write by parts is given: the pointer's own.
fn tokens(v: &JsonPointer) -> Option<Vec<String>> {
    Some(v.tokens().map(|t| t.into_owned()).collect())
}

/// What a fold was handed: each token, and the first it borrows from the text given, as
/// `handing` holds a part, its place alone. Which the read borrows the reader holds by its place.
#[derive(Default)]
struct Folded {
    tokens: Vec<Json>,
    part: Option<Json>,
    /// Where the next token's separator stands in the text.
    at: usize,
}

/// The length of the separator at `at` of a text of this form: a `/`, and in a fragment a `%2F`
/// too, which the fold reads as one.
fn separator(form: Form, text: &[u8], at: usize) -> Option<usize> {
    match text.get(at..) {
        Some([b'/', ..]) => Some(1),
        Some([b'%', b'2', b'F' | b'f', ..]) if form == Form::Fragment => Some(3),
        _ => None,
    }
}

/// Each token is handed in order, so the fold finds the token as written after its separator.
/// The fold borrows a token whose written text holds no `~`, and in a fragment no `%`: that text
/// is the token itself. A fragment's token is borrowed even where `%` stands elsewhere in the
/// text.
fn fold(form: Form, text: &[u8], mut all: Folded, token: &str) -> Folded {
    let from = all.at + separator(form, text, all.at).unwrap_or(0);
    let end = (from..text.len())
        .find(|&at| separator(form, text, at).is_some())
        .unwrap_or(text.len());
    let written = &text[from..end];
    all.at = end;
    let borrows = !written.contains(&b'~') && (form == Form::Text || !written.contains(&b'%'));
    if all.part.is_none() && borrows {
        all.part = Some(crate::reader::adapter::handing(
            Json::Null,
            token.as_bytes(),
        ));
    }
    all.tokens.push(json!(token));
    all
}

/// The parts the fold was handed, with the place of the token it borrowed where there is one.
fn folded(all: Folded) -> Json {
    let parts = Json::Array(all.tokens);
    match all.part {
        Some(mut call) => {
            call["parts"] = parts;
            call
        }
        None => parts,
    }
}

/// The listing of a format of text.
fn listing(reasons: &[&'static str]) -> Listing {
    Listing {
        options: vec![("min_length", integer_shape), ("max_length", integer_shape)],
        reasons: reasons.iter().map(|r| (*r, true)).collect(),
        constraints: vec!["min_length", "max_length"],
        value: Some(any_shape),
        defaults: vec!["max_length"],
        writes: true,
        writes_value: true,
        reads_text: true,
        text_constraints: vec!["min_length", "max_length"],
        writer_reasons: vec!["LONE_SURROGATE"],
        ..Listing::default()
    }
}

/// The reads every format of text has, of a text and of octets, each with its quiet read and its
/// check.
macro_rules! reads {
    () => {
        vec![
            asks!(read_str, pointer_fields => |f, t| f.read(t)),
            asks!(read_octets, pointer_fields => |f, t| f.read(t)),
            asks!(quiet_str, pointer_fields => |f, t| f.try_read(t)),
            asks!(quiet_octets, pointer_fields => |f, t| f.try_read(t)),
            asks!(check_str => |f, t| f.is_valid(t)),
            asks!(check_octets => |f, t| f.is_valid(t)),
            asks!(borrowed_str => |f, t| f.read_str(t)),
            asks!(borrowed_octets => |f, t| f.read_str(t).map(str::as_bytes)),
            asks!(quiet_borrowed_str => |f, t| f.try_read_str(t)),
            asks!(quiet_borrowed_octets => |f, t| f.try_read_str(t).map(str::as_bytes)),
            asks!(by_value_str(Handed::PartOrNone) => |f, t, k| f.read_value(t,
                Folded::default(), |all, token| fold(f.form(), t.as_bytes(), all, token))
                .map(|all| k(folded(all)))),
            asks!(by_value_octets(Handed::PartOrNone) => |f, t, k| f.read_value(t,
                Folded::default(), |all, token| fold(f.form(), t, all, token))
                .map(|all| k(folded(all)))),
            asks!(quiet_by_value_str(Handed::PartOrNone) => |f, t, k| f.try_read_value(t,
                Folded::default(), |all, token| fold(f.form(), t.as_bytes(), all, token))
                .map(|all| k(folded(all)))),
            asks!(quiet_by_value_octets(Handed::PartOrNone) => |f, t, k| f.try_read_value(t,
                Folded::default(), |all, token| fold(f.form(), t, all, token))
                .map(|all| k(folded(all)))),
        ]
    };
}

/// The writes every format of text has: of a pointer, of its tokens, and of a text as given, each
/// with its check.
fn writes(f: &mut Format<JsonPointerFormat, JsonPointer>) {
    let write: WriteEntry<JsonPointerFormat, JsonPointer> = asks!(write | f, v, s | f.write(s, v));
    f.writes
        .push(asks!(check write, value => |f, v| f.is_writable(v)));
    let write: WriteEntry<JsonPointerFormat, JsonPointer> =
        asks!(parts tokens => |f, p, s| f.write_parts(s, p));
    f.writes
        .push(asks!(check write, parts tokens => |f, p| f.is_writable_parts(p)));
    let text: WriteText<JsonPointerFormat> = asks!(text | f, t, s | f.write_str(s, t));
    f.write_text = Some(asks!(check text, text => |f, t| f.is_writable_str(t)));
}

/// The accessors and the builder of a format, which make and rebuilt ask, and no entry point.
const MADE_BY: &str = "made by the builder, and read back by rebuilt from its accessors";

fn rebuilt(f: &JsonPointerFormat) -> JsonPointerFormat {
    JsonPointerFormat::builder()
        .form(f.form())
        .min_length(f.min_length())
        .max_length(f.max_length())
        .build()
        .expect("the options of a format make it again")
}

fn pointer() -> Box<dyn Asks> {
    let l = listing(&["ENCODING", "START", "ESCAPE"]);
    let mut f = Format::new("pointer", l, make_pointer, pointer_of, pointer_fields);
    f.options_refusal = "BuildError";
    f.standard = Some(("STANDARD", JsonPointerFormat::STANDARD));
    f.rebuilt = Some(rebuilt);
    f.reads = reads!();
    f.reads
        .push(asks!(read_str, pointer_fields => |f, t| JsonPointer::from_str(t)).standard_only());
    writes(&mut f);
    f.writes.push(asks!(shown => |v| v.as_str().to_string()));
    f.writes.push(asks!(shown => |v| v.to_string()));
    f.refusals = refusals();
    f.unasked = ["builder", "form", "min_length", "max_length"]
        .iter()
        .map(|m| (*m, MADE_BY))
        .collect();
    f.reaches = vec![
        "JsonPointerFormatBuilder",
        "BuildError",
        "Sink",
        "Reason",
        "Constraint",
        "Form",
    ];
    Box::new(f)
}

fn fragment() -> Box<dyn Asks> {
    let l = listing(&["CHARACTER", "PERCENT", "ENCODING", "START", "ESCAPE"]);
    let mut f = Format::new("fragment", l, make_fragment, pointer_of, pointer_fields);
    f.options_refusal = "BuildError";
    f.standard = Some(("FRAGMENT", JsonPointerFormat::FRAGMENT));
    f.rebuilt = Some(rebuilt);
    f.reads = reads!();
    writes(&mut f);
    f.writes.push(asks!(shown => |v| v.to_fragment()));
    f.refusals = refusals();
    f.unasked = ["builder", "form", "min_length", "max_length"]
        .iter()
        .map(|m| (*m, MADE_BY))
        .collect();
    f.reaches = vec![
        "JsonPointerFormatBuilder",
        "BuildError",
        "Sink",
        "Reason",
        "Constraint",
        "Form",
    ];
    Box::new(f)
}

/// What `array-index` answers of a token: whether it is an array index, its value where it has
/// one, and whether it is `-`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Index {
    array_index: bool,
    value: Option<u64>,
    after_last: bool,
}

fn index_of(value: &Json) -> Result<Index, &'static str> {
    let whether = |name| {
        value
            .get(name)
            .and_then(Json::as_bool)
            .ok_or("no member of a boolean")
    };
    Ok(Index {
        array_index: whether("array_index")?,
        value: value.get("value").and_then(Json::as_u64),
        after_last: whether("after_last")?,
    })
}

fn index_fields(v: &Index) -> Json {
    let mut out = serde_json::Map::new();
    out.insert("array_index".into(), json!(v.array_index));
    if let Some(n) = v.value {
        out.insert("value".into(), json!(n));
    }
    out.insert("after_last".into(), json!(v.after_last));
    Value::Object(out)
}

fn index() -> Box<dyn Asks> {
    let l = Listing {
        value: Some(any_shape),
        reads_text: true,
        ..Listing::default()
    };
    let mut f = Format::new(
        "array-index",
        l,
        |_| Made::Format(()),
        index_of,
        index_fields,
    );
    f.reads.push(
        asks!(read_str, index_fields => |f, t| array_index(t).sure().map(|value| {
            Index { array_index: is_array_index(t), value, after_last: is_after_last(t) }
        })),
    );
    Box::new(f)
}
