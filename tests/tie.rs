//! A caller that binds a field's type to one read and one write of a configured format, as a
//! schema's serializer does: the facets of a type make one format, and each type the field may be
//! is bound to a read of the shape `(&str) -> Result<V, E>` and a write of the shape
//! `(&mut String, &V) -> Result<(), E>`, found by the type and by no name. A caller's own type is
//! bound through the fold and the write of parts. It uses the public surface alone.

use ltr8_jsonpointer::{BuildError, Form, JsonPointer, JsonPointerFormat, JsonPointerParserError};

/// The facets a schema gives a pointer's type, as a serializer holds them.
#[derive(Clone, Copy)]
struct Facets {
    fragment: bool,
    min_length: Option<u64>,
    max_length: Option<u64>,
}

impl Facets {
    fn format(self) -> Result<JsonPointerFormat, BuildError> {
        let mut builder = JsonPointerFormat::builder().form(if self.fragment {
            Form::Fragment
        } else {
            Form::Text
        });
        if let Some(min) = self.min_length {
            builder = builder.min_length(min);
        }
        if let Some(max) = self.max_length {
            builder = builder.max_length(max);
        }
        builder.build()
    }
}

/// A caller's error, made at the call from the library's and the text the caller gave.
#[derive(Debug, PartialEq)]
struct FieldError {
    text: Option<String>,
    error: JsonPointerParserError,
}

type Read<V> = Box<dyn Fn(&str) -> Result<V, FieldError>>;
type Write<V> = Box<dyn Fn(&mut String, &V) -> Result<(), FieldError>>;

/// A field's read and write of one type.
struct Binding<V> {
    read: Read<V>,
    write: Write<V>,
}

/// What a field's type is bound by: the one read and the one write of a format for that type.
trait Bound: Sized + 'static {
    fn bind(format: JsonPointerFormat) -> Binding<Self>;
}

impl Bound for JsonPointer {
    fn bind(format: JsonPointerFormat) -> Binding<Self> {
        Binding {
            read: Box::new(move |text| {
                format.read(text).map_err(|error| FieldError {
                    text: Some(text.to_owned()),
                    error,
                })
            }),
            write: Box::new(move |sink, pointer| {
                format
                    .write(sink, pointer)
                    .map_err(|error| FieldError { text: None, error })
            }),
        }
    }
}

impl Bound for String {
    fn bind(format: JsonPointerFormat) -> Binding<Self> {
        Binding {
            read: Box::new(move |text| {
                format
                    .read_str(text)
                    .map(str::to_owned)
                    .map_err(|error| FieldError {
                        text: Some(text.to_owned()),
                        error,
                    })
            }),
            write: Box::new(move |sink, text| {
                format.write_str(sink, text).map_err(|error| FieldError {
                    text: Some(text.clone()),
                    error,
                })
            }),
        }
    }
}

/// A caller's own type: the path of a document's members, as a list of keys.
#[derive(Debug, Clone, PartialEq)]
struct Path(Vec<String>);

impl Bound for Path {
    fn bind(format: JsonPointerFormat) -> Binding<Self> {
        Binding {
            read: Box::new(move |text| {
                format
                    .read_value(text, Vec::new(), |mut keys, token| {
                        keys.push(token.to_owned());
                        keys
                    })
                    .map(Path)
                    .map_err(|error| FieldError {
                        text: Some(text.to_owned()),
                        error,
                    })
            }),
            write: Box::new(move |sink, path| {
                format
                    .write_parts(sink, &path.0)
                    .map_err(|error| FieldError { text: None, error })
            }),
        }
    }
}

fn round_trip<V: Bound + PartialEq + core::fmt::Debug>(facets: Facets, text: &str, value: &V) {
    let binding = V::bind(facets.format().unwrap());
    assert_eq!((binding.read)(text).as_ref(), Ok(value));
    let mut written = String::new();
    (binding.write)(&mut written, value).unwrap();
    assert_eq!((binding.read)(&written).as_ref(), Ok(value), "{written}");
}

#[test]
fn each_type_is_bound_to_one_read_and_one_write_of_a_format() {
    let text = Facets {
        fragment: false,
        min_length: None,
        max_length: Some(64),
    };
    let fragment = Facets {
        fragment: true,
        min_length: Some(2),
        max_length: None,
    };
    let keys = Path(vec!["a/b".into(), "\u{e9}".into()]);
    round_trip(text, "/a~1b/\u{e9}", &JsonPointer::from_tokens(&keys.0));
    round_trip(text, "/a~1b/\u{e9}", &String::from("/a~1b/\u{e9}"));
    round_trip(text, "/a~1b/\u{e9}", &keys);
    round_trip(fragment, "/a~1b/%C3%A9", &JsonPointer::from_tokens(&keys.0));
    round_trip(fragment, "/a%7E1b/%c3%a9", &String::from("/a%7E1b/%c3%a9"));
    round_trip(fragment, "/a%7E1b/%c3%a9", &keys);
}

#[test]
fn a_bound_read_answers_the_callers_error_holding_its_text() {
    let binding = Path::bind(
        Facets {
            fragment: false,
            min_length: None,
            max_length: Some(4),
        }
        .format()
        .unwrap(),
    );
    let refused = (binding.read)("/abcde").unwrap_err();
    assert_eq!(refused.text.as_deref(), Some("/abcde"));
    assert!(matches!(
        refused.error,
        JsonPointerParserError::Length {
            count: 6,
            bound: 4,
            ..
        }
    ));
    let mut sink = String::new();
    let refused = (binding.write)(&mut sink, &Path(vec!["abcd".into()])).unwrap_err();
    assert_eq!(refused.text, None);
    assert!(sink.is_empty());
}
