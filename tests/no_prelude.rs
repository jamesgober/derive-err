//! Generated code uses absolute paths only: it compiles with no prelude and
//! with user items named like the ones it uses.

#![deny(warnings, missing_docs, unreachable_pub)]
#![forbid(unsafe_code)]

//! Test crate.

mod hostile {
    #![no_implicit_prelude]
    #![allow(dead_code, unreachable_pub)]

    struct Option;
    struct Result;
    struct Some;
    struct None;
    struct Box;
    struct Display;
    struct Error;
    struct Location;
    struct Code;
    struct From;
    mod core {}
    mod define_err {}

    /// Errors with metadata.
    #[derive(::core::fmt::Debug, ::derive_err::Error)]
    #[namespace("HOST")]
    #[retired(5)]
    pub enum Hostile {
        /// A.
        #[error("value {0} and {named}", named = 1)]
        #[code(1, name = FIRST, help = "Fix it.")]
        #[category(Unavailable)]
        #[severity(WARNING)]
        #[kinds(ERROR | SECURITY)]
        A(u8),
        /// B.
        #[error("wrapped")]
        B(#[from] ::std::io::Error, #[location] ::define_err::Location),
        /// C.
        #[error(transparent)]
        C(
            ::std::boxed::Box<
                dyn ::core::error::Error + ::core::marker::Send + ::core::marker::Sync,
            >,
        ),
        /// D.
        #[error("{path}")]
        D { path: ::std::path::PathBuf },
    }

    /// A plain struct.
    #[derive(::core::fmt::Debug, ::derive_err::Error)]
    #[error("plain {inner}")]
    pub struct Plain {
        inner: u8,
    }

    /// A generic one.
    #[derive(::core::fmt::Debug, ::derive_err::Error)]
    pub enum Generic<T> {
        /// G.
        #[error("value {0}")]
        Value(T),
    }
}

#[test]
fn test_hostile_names_change_nothing() {
    use define_err::ErrorInfo;
    let e = hostile::Hostile::A(3);
    assert_eq!(e.to_string(), "value 3 and 1");
    assert_eq!(e.code(), Some(hostile::Hostile::FIRST));
    assert_eq!(hostile::Hostile::CATALOG.len(), 2);
    let g: hostile::Generic<u8> = hostile::Generic::Value(1);
    assert_eq!(g.to_string(), "value 1");
}
