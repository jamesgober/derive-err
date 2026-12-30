//! Shapes at the edges of the grammar.

#![allow(dead_code)]

use define_err::ErrorInfo;
use derive_err::Error;

#[derive(Debug, Error)]
pub enum Empty {}

#[derive(Debug, Error)]
pub enum WithDiscriminants {
    #[error("one")]
    One = 1,
    #[error("five")]
    Five = 5,
}

#[derive(Debug, Error)]
pub enum EmptyForms {
    #[error("braces")]
    Braces {},
    #[error("parens")]
    Parens(),
}

#[derive(Debug, Error)]
#[error("buffer of {N} bytes is full: {0:?}")]
pub struct Full<const N: usize>(pub [u8; N]);

#[derive(Debug, Error)]
pub enum Bounded<F>
where
    F: Fn() -> u8,
{
    #[error("callback failed with {}", (.0)())]
    Callback(F),
}

#[derive(Debug, Error)]
pub enum Nested<T: Clone + Default = Vec<Option<u8>>> {
    #[error("nested {0:?}")]
    Nested(Option<Vec<T>>),
}

#[derive(Debug, Error)]
pub enum Attrs {
    /// Documented.
    #[error("doc {value}")]
    #[allow(clippy::doc_markdown)]
    Documented {
        /// A field doc.
        value: u8,
    },
}

#[derive(Debug, Error)]
pub enum Keywords {
    #[error("{type} {match}")]
    Raw { r#type: u8, r#match: u8 },
}

/// No `#[error]` anywhere: the user writes `Display`.
#[derive(Debug, Error)]
pub enum OwnDisplay {
    A,
}

impl core::fmt::Display for OwnDisplay {
    fn fmt(&self, f: &mut core::fmt::Formatter<'_>) -> core::fmt::Result {
        f.write_str("own")
    }
}

#[derive(Debug, Error)]
#[namespace("U")]
#[error("unit with a code")]
#[code(3, name = UNIT, help = "Nothing to do.")]
pub struct Unit;

#[test]
fn test_edge_shapes() {
    assert_eq!(WithDiscriminants::Five.to_string(), "five");
    assert_eq!(EmptyForms::Braces {}.to_string(), "braces");
    assert_eq!(EmptyForms::Parens().to_string(), "parens");
    assert_eq!(
        Full::<2>([1, 2]).to_string(),
        "buffer of 2 bytes is full: [1, 2]"
    );
    assert_eq!(
        Bounded::Callback(|| 7).to_string(),
        "callback failed with 7"
    );
    assert_eq!(Nested::<u8>::Nested(None).to_string(), "nested None");
    assert_eq!(Attrs::Documented { value: 1 }.to_string(), "doc 1");
    assert_eq!(
        Keywords::Raw {
            r#type: 1,
            r#match: 2
        }
        .to_string(),
        "1 2"
    );
    assert_eq!(OwnDisplay::A.to_string(), "own");
    assert_eq!(OwnDisplay::A.type_name(), "OwnDisplay::A");
    assert_eq!(Unit.code(), Some(Unit::UNIT));
    assert_eq!(Unit.type_name(), "Unit");
    assert_eq!(Full::<1>([0]).type_name(), "Full");
}

#[test]
fn test_many_variants() {
    macro_rules! many {
        ($($v:ident)*) => {
            #[derive(Debug, Error)]
            pub enum Many { $( #[error("variant")] $v, )* }
        };
    }
    many! { A0 A1 A2 A3 A4 A5 A6 A7 A8 A9 B0 B1 B2 B3 B4 B5 B6 B7 B8 B9 C0 C1 C2 C3 C4 C5 C6 C7 C8 C9 }
    assert_eq!(Many::C9.to_string(), "variant");
}
