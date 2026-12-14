//! The options: which make a parser, which do not, and what a parser is equal to.

use ltr8_jsonpointer::{BuildError, JsonPointerParser, JsonPointerParserBuilder};

type Build = fn(Option<usize>, Option<usize>) -> Result<JsonPointerParser, BuildError>;

fn pointer(min: Option<usize>, max: Option<usize>) -> Result<JsonPointerParser, BuildError> {
    set(JsonPointerParser::builder(), min, max).build()
}

fn fragment(min: Option<usize>, max: Option<usize>) -> Result<JsonPointerParser, BuildError> {
    set(JsonPointerParser::fragment_builder(), min, max).build()
}

fn set(
    mut builder: JsonPointerParserBuilder,
    min: Option<usize>,
    max: Option<usize>,
) -> JsonPointerParserBuilder {
    if let Some(min) = min {
        builder = builder.min_length(min);
    }
    if let Some(max) = max {
        builder = builder.max_length(max);
    }
    builder
}

#[test]
fn options_that_admit_something_make_a_parser() {
    // Each end of each option, for each kind.
    for (build, bound, default) in [
        (pointer as Build, 8192, 1024),
        (fragment as Build, 65536, 8192),
    ] {
        assert!(build(None, None).is_ok());
        assert!(build(None, Some(0)).is_ok());
        assert!(build(None, Some(bound)).is_ok());
        assert!(build(Some(0), None).is_ok());
        assert!(build(Some(default), None).is_ok());
        assert!(build(Some(bound), Some(bound)).is_ok());
        assert!(build(Some(0), Some(0)).is_ok());
        assert!(build(Some(5), Some(5)).is_ok());
        assert!(build(Some(5), Some(6)).is_ok());
    }
}

#[test]
fn options_that_admit_nothing_make_no_parser() {
    let above =
        |kind: &str, bound: usize| format!("max_length is above {bound}, the most for a {kind}");
    for (build, bound, default, kind) in [
        (pointer as Build, 8192, 1024, "pointer"),
        (fragment as Build, 65536, 8192, "fragment"),
    ] {
        let refused = |min, max| build(min, max).unwrap_err().to_string();
        assert_eq!(refused(None, Some(bound + 1)), above(kind, bound));
        assert_eq!(refused(None, Some(usize::MAX)), above(kind, bound));
        // Past 32 bits is refused and not cut to a smaller number.
        #[cfg(target_pointer_width = "64")]
        assert_eq!(refused(None, Some((1 << 32) + 5)), above(kind, bound));
        assert_eq!(refused(Some(1), Some(0)), "min_length is above max_length");
        assert_eq!(
            refused(Some(default + 1), None),
            "min_length is above max_length"
        );
        assert_eq!(
            refused(Some(usize::MAX), None),
            "min_length is above max_length"
        );
        assert_eq!(
            refused(Some(bound + 1), Some(bound)),
            "min_length is above max_length"
        );
        // Both broken: the first that is named is the `max_length`.
        assert_eq!(
            refused(Some(bound + 2), Some(bound + 1)),
            above(kind, bound)
        );
    }
}

/// The bound is each kind's own, and the default is each kind's own.
#[test]
fn the_bound_and_the_default_are_each_kinds_own() {
    assert!(pointer(None, Some(8193)).is_err() && fragment(None, Some(8193)).is_ok());
    assert!(pointer(Some(1025), None).is_err() && fragment(Some(1025), None).is_ok());
    assert!(fragment(Some(8193), None).is_err());
}

/// A setter that is called twice keeps the second, with two lists of options that are valid and
/// differ.
#[test]
fn an_option_given_twice_keeps_the_second() {
    let twice = JsonPointerParser::builder()
        .max_length(10)
        .min_length(1)
        .max_length(20)
        .min_length(2)
        .build()
        .unwrap();
    assert_eq!(twice, pointer(Some(2), Some(20)).unwrap());
    assert_ne!(twice, pointer(Some(1), Some(10)).unwrap());
    assert_ne!(twice, pointer(Some(1), Some(20)).unwrap());
    assert_ne!(twice, pointer(Some(2), Some(10)).unwrap());
    // What it admits is the second's.
    let long = format!("/{}", "a".repeat(19));
    assert!(twice.is_valid(&long) && !twice.is_valid(&format!("{long}a")));
    assert!(!twice.is_valid("/"));
    // The first of two that cannot both be built is not the one judged.
    let mended = JsonPointerParser::builder()
        .min_length(50)
        .min_length(5)
        .build();
    assert_eq!(mended, pointer(Some(5), None));
}

/// Two parsers are equal when they read the same kind of text and were made of the same options.
#[test]
fn two_parsers_are_equal_when_made_of_the_same_options() {
    assert_eq!(pointer(None, None), pointer(None, None));
    assert_eq!(pointer(Some(1), Some(2)), pointer(Some(1), Some(2)));
    assert_ne!(pointer(None, None), fragment(None, None));
    assert_ne!(pointer(Some(1), None), fragment(Some(1), None));
    assert_ne!(pointer(None, None), pointer(Some(0), None));
    assert_ne!(pointer(None, None), pointer(None, Some(1024)));
    assert_ne!(fragment(None, None), fragment(None, Some(8192)));
    assert_ne!(pointer(Some(1), Some(2)), pointer(Some(2), Some(3)));
    // The same options hash alike.
    use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
    let hash = |parser: &JsonPointerParser| {
        BuildHasherDefault::<DefaultHasher>::default().hash_one(parser)
    };
    assert_eq!(
        hash(&pointer(Some(1), Some(2)).unwrap()),
        hash(&pointer(Some(1), Some(2)).unwrap())
    );
    assert_ne!(
        hash(&pointer(Some(1), Some(2)).unwrap()),
        hash(&pointer(Some(1), Some(3)).unwrap())
    );
}
