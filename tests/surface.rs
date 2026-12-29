//! The public surface: what a program may rely on of the types.

// An arm for the rest is unreachable where an enum cannot gain a member, so it is an error here.
#![deny(unreachable_patterns)]

use std::any::TypeId;
use std::borrow::Cow;
use std::error::Error;
use std::fmt::{Debug, Display};
use std::hash::Hash;
use std::panic::{RefUnwindSafe, UnwindSafe};
use std::str::FromStr;

use ltr8_jsonpointer::{
    BuildError, Constraint, Form, JsonPointer, JsonPointerFormat, JsonPointerFormatBuilder,
    JsonPointerParserError, Reason,
};

fn everywhere<T: Send + Sync + Unpin + UnwindSafe + RefUnwindSafe + Debug>() {}

#[test]
fn the_types_are_send_sync_unwind_safe_and_debug() {
    everywhere::<JsonPointer>();
    everywhere::<JsonPointerFormat>();
    everywhere::<JsonPointerFormatBuilder>();
    everywhere::<JsonPointerParserError>();
    everywhere::<BuildError>();
    everywhere::<Reason>();
    everywhere::<Constraint>();
    everywhere::<Form>();
}

fn copy_eq_hash<T: Copy + Eq + Hash>() {}

/// What a program may do with each type: copy it, compare it, and key a map by it.
#[test]
fn every_public_type_but_the_pointer_is_copy_eq_and_hash() {
    copy_eq_hash::<JsonPointerFormat>();
    copy_eq_hash::<JsonPointerFormatBuilder>();
    copy_eq_hash::<JsonPointerParserError>();
    copy_eq_hash::<BuildError>();
    copy_eq_hash::<Reason>();
    copy_eq_hash::<Constraint>();
    copy_eq_hash::<Form>();
}

fn value<T: Clone + Eq + Hash + Default + Display + FromStr<Err = JsonPointerParserError>>() {}

/// A pointer is a value of its own: it is cloned, compared, hashed, written and read as a string,
/// and its default is the pointer of no token. It is a type of its own and no alias of a string.
#[test]
fn a_pointer_is_a_value_of_a_type_of_its_own() {
    value::<JsonPointer>();
    assert_ne!(TypeId::of::<JsonPointer>(), TypeId::of::<String>());
    assert_ne!(TypeId::of::<JsonPointer>(), TypeId::of::<&str>());
    assert_eq!(JsonPointer::default().as_str(), "");
}

/// The reads give a `Result` of the pointer and of the one error type, which is not wrapped.
#[test]
fn a_read_gives_the_pointer_or_the_error_itself() {
    let format = JsonPointerFormat::builder().build().unwrap();
    let _: Result<JsonPointer, JsonPointerParserError> = JsonPointerFormat::STANDARD.read("");
    let _: Result<JsonPointer, JsonPointerParserError> = JsonPointerFormat::FRAGMENT.read("");
    let _: Result<JsonPointer, JsonPointerParserError> = format.read(b"");
    let _: Result<JsonPointer, JsonPointerParserError> = "".parse::<JsonPointer>();
    let _: Result<JsonPointerFormat, BuildError> = JsonPointerFormat::builder().build();
    let _: Result<JsonPointerFormat, BuildError> =
        JsonPointerFormat::builder().form(Form::Fragment).build();
    // The reads take text of every kind that gives its bytes, borrowed.
    let text = String::from("/a");
    assert_eq!(
        JsonPointerFormat::STANDARD.read(&text),
        JsonPointerFormat::STANDARD.read("/a")
    );
    assert_eq!(
        JsonPointerFormat::STANDARD.read(text.as_bytes()),
        JsonPointerFormat::STANDARD.read("/a")
    );
    assert_eq!(
        JsonPointerFormat::STANDARD.read(&text.clone().into_bytes()),
        JsonPointerFormat::STANDARD.read("/a")
    );
    assert_eq!(
        JsonPointerFormat::STANDARD.read(&b"/a"),
        JsonPointerFormat::STANDARD.read("/a")
    );
}

#[test]
fn a_refusal_is_one_error_with_no_source() {
    let syntax = JsonPointerFormat::STANDARD.read("a").unwrap_err();
    let option = JsonPointerFormat::builder()
        .max_length(1)
        .build()
        .unwrap()
        .read("/ab")
        .unwrap_err();
    let build = JsonPointerFormat::builder()
        .min_length(2)
        .max_length(1)
        .build()
        .unwrap_err();
    for error in [&syntax as &dyn Error, &option, &build] {
        assert!(error.source().is_none());
    }
    // It is an error that a `?` boxes.
    fn read() -> Result<JsonPointer, Box<dyn Error>> {
        Ok(JsonPointerFormat::STANDARD.read("a")?)
    }
    assert!(read().is_err());
}

/// The enums may gain a member, so that a `match` has an arm for the rest, and a refusal's
/// variants cannot be made by a program: a `compile_fail` doctest on `JsonPointerParserError` holds
/// that.
#[test]
fn the_errors_and_their_enums_may_gain_a_member() {
    let reason = |reason: Reason| match reason {
        Reason::Character | Reason::Percent | Reason::Encoding | Reason::Start | Reason::Escape => {
            "known"
        }
        _ => "another",
    };
    assert_eq!(reason(Reason::Escape), "known");
    let constraint = |constraint: Constraint| match constraint {
        Constraint::MinLength | Constraint::MaxLength => "known",
        _ => "another",
    };
    assert_eq!(constraint(Constraint::MinLength), "known");
    let error = |error: JsonPointerParserError| match error {
        JsonPointerParserError::Syntax { .. } | JsonPointerParserError::Length { .. } => "known",
        _ => "another",
    };
    assert_eq!(
        error(JsonPointerFormat::STANDARD.read("a").unwrap_err()),
        "known"
    );
}

/// The members of each variant of a refusal, exactly: a read says nothing of the text but these.
#[test]
fn a_refusal_has_the_members_it_is_stated_to_have() {
    let JsonPointerParserError::Syntax { reason, index, .. } =
        JsonPointerFormat::STANDARD.read("/\u{e9}~").unwrap_err()
    else {
        panic!("a refusal of the syntax");
    };
    assert_eq!((reason, index), (Reason::Escape, 3));
    let format = JsonPointerFormat::builder().max_length(1).build().unwrap();
    let JsonPointerParserError::Length { constraint, .. } = format.read("/ab").unwrap_err() else {
        panic!("a refusal of an option");
    };
    assert_eq!(constraint, Constraint::MaxLength);
}

/// A token is borrowed from the pointer where it has no escape, and made where it has one.
#[test]
fn a_token_is_borrowed_unless_it_is_decoded() {
    let pointer = JsonPointerFormat::STANDARD.read("/a/b~0c/d~1/").unwrap();
    let tokens: Vec<Cow<str>> = pointer.tokens().collect();
    assert_eq!(tokens, ["a", "b~c", "d/", ""]);
    let borrowed: Vec<bool> = tokens
        .iter()
        .map(|t| matches!(t, Cow::Borrowed(_)))
        .collect();
    assert_eq!(borrowed, [true, false, false, true]);
}

/// A format and its builder are `const`, so a `static` holds one that uses both options.
#[test]
fn a_format_and_a_builder_can_be_constants() {
    static POINTER: JsonPointerFormat = match JsonPointerFormat::builder()
        .min_length(1)
        .max_length(8192)
        .build()
    {
        Ok(format) => format,
        Err(_) => panic!("no such format"),
    };
    static FRAGMENT: JsonPointerFormat = match JsonPointerFormat::builder()
        .form(Form::Fragment)
        .max_length(65536)
        .min_length(2)
        .build()
    {
        Ok(format) => format,
        Err(_) => panic!("no such format"),
    };
    assert!(POINTER.is_valid("/a"));
    assert!(!POINTER.is_valid(""));
    assert!(FRAGMENT.is_valid("/%41"));
    assert!(!FRAGMENT.is_valid("/"));
}

/// The library has one dependency, ltr8-unicode-units at 1.0, from crates.io and by no path or
/// git, and the one dev-dependency reads the suite.
#[test]
fn the_library_has_one_dependency_and_it_is_ltr8_unicode_units() {
    let manifest = include_str!("../Cargo.toml");
    let tables: Vec<&str> = manifest
        .lines()
        .filter(|line| line.starts_with('['))
        .collect();
    assert!(tables.contains(&"[dependencies]"), "{tables:?}");
    let dependencies: Vec<&str> = manifest
        .split("[dependencies]")
        .nth(1)
        .unwrap()
        .lines()
        .skip(1)
        .take_while(|line| !line.starts_with('['))
        .filter(|line| !line.trim().is_empty())
        .collect();
    assert_eq!(dependencies, ["ltr8-unicode-units = \"1.0\""]);
    assert!(
        !tables
            .iter()
            .any(|table| table.starts_with("[dependencies.")),
        "{tables:?}"
    );
    assert!(
        !tables
            .iter()
            .any(|table| table.starts_with("[build-dependencies")),
        "{tables:?}"
    );
    // The version is the one the changelog's newest section names.
    let version = |text: &str, prefix: &str, suffix: &str| -> String {
        let line = text
            .lines()
            .find(|line| line.starts_with(prefix) && line.ends_with(suffix))
            .expect("a version");
        line[prefix.len()..line.len() - suffix.len()].to_string()
    };
    let changelog = include_str!("../CHANGELOG.md");
    let heading = changelog
        .lines()
        .find(|line| line.starts_with("## ") && line.contains(" - "))
        .expect("a released section");
    assert_eq!(
        version(manifest, "version = \"", "\""),
        heading["## ".len()..heading.find(" - ").unwrap()]
    );
}

/// The library forbids unsafe code by a line of its own, which `Cargo.toml` alone would not hold:
/// the lint there is only denied, so that the one test that counts allocations may allow it.
#[test]
fn the_library_forbids_unsafe_code_by_its_own_line() {
    let lib = include_str!("../src/lib.rs");
    assert!(
        lib.lines().any(|line| line == "#![forbid(unsafe_code)]"),
        "src/lib.rs has no line #![forbid(unsafe_code)]"
    );
}
