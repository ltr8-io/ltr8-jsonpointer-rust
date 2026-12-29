//! The options: which make a format, which do not, what a format answers of them, and what it is
//! equal to.

use ltr8_jsonpointer::{BuildError, Form, JsonPointerFormat, JsonPointerFormatBuilder};

type Build = fn(Option<u64>, Option<u64>) -> Result<JsonPointerFormat, BuildError>;

fn pointer(min: Option<u64>, max: Option<u64>) -> Result<JsonPointerFormat, BuildError> {
    set(JsonPointerFormat::builder(), min, max).build()
}

fn fragment(min: Option<u64>, max: Option<u64>) -> Result<JsonPointerFormat, BuildError> {
    set(JsonPointerFormat::builder().form(Form::Fragment), min, max).build()
}

fn set(
    mut builder: JsonPointerFormatBuilder,
    min: Option<u64>,
    max: Option<u64>,
) -> JsonPointerFormatBuilder {
    if let Some(min) = min {
        builder = builder.min_length(min);
    }
    if let Some(max) = max {
        builder = builder.max_length(max);
    }
    builder
}

#[test]
fn options_that_admit_something_make_a_format() {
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
fn options_that_admit_nothing_make_no_format() {
    let above =
        |kind: &str, bound: u64| format!("max_length is above {bound}, the most for a {kind}");
    for (build, bound, default, kind) in [
        (pointer as Build, 8192, 1024, "pointer"),
        (fragment as Build, 65536, 8192, "fragment"),
    ] {
        let refused = |min, max| build(min, max).unwrap_err().to_string();
        assert_eq!(refused(None, Some(bound + 1)), above(kind, bound));
        assert_eq!(refused(None, Some(u64::MAX)), above(kind, bound));
        // Past 32 bits is refused and not cut to a smaller number.
        assert_eq!(refused(None, Some((1 << 32) + 5)), above(kind, bound));
        assert_eq!(refused(Some(1), Some(0)), "min_length is above max_length");
        assert_eq!(
            refused(Some(default + 1), None),
            "min_length is above max_length"
        );
        assert_eq!(
            refused(Some(u64::MAX), None),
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
    let twice = JsonPointerFormat::builder()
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
    let mended = JsonPointerFormat::builder()
        .min_length(50)
        .min_length(5)
        .build();
    assert_eq!(mended, pointer(Some(5), None));
}

/// Two formats are equal where they read the same form under the same bounds in force, so a
/// bound given as its default makes the format of none.
#[test]
fn two_formats_are_equal_where_their_options_in_force_are() {
    assert_eq!(pointer(None, None), pointer(None, None));
    assert_eq!(pointer(Some(1), Some(2)), pointer(Some(1), Some(2)));
    assert_ne!(pointer(None, None), fragment(None, None));
    assert_ne!(pointer(Some(1), None), fragment(Some(1), None));
    assert_eq!(pointer(None, None), pointer(Some(0), None));
    assert_eq!(pointer(None, None), pointer(None, Some(1024)));
    assert_eq!(pointer(None, None), Ok(JsonPointerFormat::STANDARD));
    assert_eq!(fragment(None, None), fragment(None, Some(8192)));
    assert_eq!(fragment(None, None), Ok(JsonPointerFormat::FRAGMENT));
    assert_eq!(JsonPointerFormat::default(), JsonPointerFormat::STANDARD);
    assert_ne!(pointer(Some(1), Some(2)), pointer(Some(2), Some(3)));
    // The same options hash alike.
    use std::hash::{BuildHasher, BuildHasherDefault, DefaultHasher};
    let hash = |format: &JsonPointerFormat| {
        BuildHasherDefault::<DefaultHasher>::default().hash_one(format)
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

/// The accessors answer the options in force, the defaults included, and a format built again
/// from them is equal to the first.
#[test]
fn a_format_built_again_from_its_accessors_is_equal() {
    assert_eq!(JsonPointerFormat::STANDARD.form(), Form::Text);
    assert_eq!(JsonPointerFormat::STANDARD.min_length(), 0);
    assert_eq!(JsonPointerFormat::STANDARD.max_length(), 1024);
    assert_eq!(JsonPointerFormat::FRAGMENT.form(), Form::Fragment);
    assert_eq!(JsonPointerFormat::FRAGMENT.max_length(), 8192);
    for build in [pointer as Build, fragment as Build] {
        for (min, max) in [
            (None, None),
            (Some(3), None),
            (None, Some(7)),
            (Some(2), Some(9)),
        ] {
            let format = build(min, max).unwrap();
            let again = JsonPointerFormat::builder()
                .form(format.form())
                .min_length(format.min_length())
                .max_length(format.max_length())
                .build();
            assert_eq!(again, Ok(format));
        }
    }
    assert_eq!(pointer(Some(3), Some(7)).unwrap().min_length(), 3);
    assert_eq!(pointer(Some(3), Some(7)).unwrap().max_length(), 7);
    assert_eq!(fragment(Some(3), None).unwrap().max_length(), 8192);
}
