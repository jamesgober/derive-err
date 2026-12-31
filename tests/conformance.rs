//! The same types derived with thiserror and with derive-err give the same
//! `Display` text and the same `source()` chain.

#![allow(dead_code)]

use std::fmt::Display;

/// Declares a module per crate with the same enum body.
macro_rules! both {
    ($($body:tt)*) => {
        mod ours {
            #[allow(unused_imports)]
            use super::*;
            use derive_err::Error;
            $($body)*
        }
        mod theirs {
            #[allow(unused_imports)]
            use super::*;
            use thiserror::Error;
            $($body)*
        }
    };
}

fn chain(e: &dyn std::error::Error) -> Vec<String> {
    let mut out = vec![e.to_string()];
    let mut next = e.source();
    while let Some(s) = next {
        out.push(s.to_string());
        next = s.source();
    }
    out
}

fn same(a: &impl std::error::Error, b: &impl std::error::Error) {
    assert_eq!(chain(a), chain(b));
}

mod shapes {
    use super::*;

    both! {
        #[derive(Debug)]
        #[derive(Error)]
        pub enum E {
            #[error("page {page} not found")]
            NotFound { page: u64 },
            #[error("bad magic: found {found:#010x}, expected {expected:#010x}")]
            BadMagic { found: u32, expected: u32 },
            #[error("short read on page {0}: got {1} bytes")]
            ShortRead(u64, usize),
            #[error("page 0 is not a valid superblock")]
            Invalid,
            #[error("{0:?} and {0} and {1:>5}")]
            Mixed(String, u8),
            #[error("sum is {}", .a + .b)]
            Sum { a: u32, b: u32 },
            #[error("named {x}", x = .a * 2)]
            Named { a: u32 },
            #[error("{{literal}} braces {a}")]
            Braces { a: u8 },
            #[error("raw {type}")]
            Raw { r#type: u8 },
            #[error("path {0}")]
            Path(std::path::PathBuf),
        }
    }

    #[test]
    fn test_messages_match_thiserror() {
        same(
            &ours::E::NotFound { page: 7 },
            &theirs::E::NotFound { page: 7 },
        );
        same(
            &ours::E::BadMagic {
                found: 1,
                expected: 0xdead,
            },
            &theirs::E::BadMagic {
                found: 1,
                expected: 0xdead,
            },
        );
        same(&ours::E::ShortRead(3, 9), &theirs::E::ShortRead(3, 9));
        same(&ours::E::Invalid, &theirs::E::Invalid);
        same(
            &ours::E::Mixed("x".into(), 4),
            &theirs::E::Mixed("x".into(), 4),
        );
        same(&ours::E::Sum { a: 1, b: 2 }, &theirs::E::Sum { a: 1, b: 2 });
        same(&ours::E::Named { a: 21 }, &theirs::E::Named { a: 21 });
        same(&ours::E::Braces { a: 1 }, &theirs::E::Braces { a: 1 });
        same(&ours::E::Raw { r#type: 5 }, &theirs::E::Raw { r#type: 5 });
        same(
            &ours::E::Path("/a/b".into()),
            &theirs::E::Path("/a/b".into()),
        );
        assert_eq!(
            ours::E::ShortRead(3, 9).to_string(),
            "short read on page 3: got 9 bytes"
        );
    }
}

mod sources {
    use super::*;

    #[derive(Debug)]
    pub struct Leaf;
    impl Display for Leaf {
        fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
            f.write_str("leaf")
        }
    }
    impl std::error::Error for Leaf {}

    both! {
        #[derive(Debug, Error)]
        pub enum E {
            #[error("io: {0}")]
            Io(#[from] std::io::Error),
            #[error("on line {line}")]
            Parse { line: u32, #[source] cause: Leaf },
            #[error("lost")]
            Lost { source: Option<Leaf> },
            #[error("boxed")]
            Boxed(#[source] Box<dyn std::error::Error + Send + Sync>),
            #[error(transparent)]
            Through(Box<E>),
        }
    }

    #[test]
    fn test_sources_match_thiserror() {
        let io = || std::io::Error::other("disk");
        same(&ours::E::from(io()), &theirs::E::from(io()));
        same(
            &ours::E::Parse {
                line: 2,
                cause: Leaf,
            },
            &theirs::E::Parse {
                line: 2,
                cause: Leaf,
            },
        );
        same(
            &ours::E::Lost { source: Some(Leaf) },
            &theirs::E::Lost { source: Some(Leaf) },
        );
        same(
            &ours::E::Lost { source: None },
            &theirs::E::Lost { source: None },
        );
        same(
            &ours::E::Boxed(Box::new(Leaf)),
            &theirs::E::Boxed(Box::new(Leaf)),
        );
        same(
            &ours::E::Through(Box::new(ours::E::Parse {
                line: 1,
                cause: Leaf,
            })),
            &theirs::E::Through(Box::new(theirs::E::Parse {
                line: 1,
                cause: Leaf,
            })),
        );
    }
}

mod structs {
    use super::*;

    both! {
        #[derive(Debug, Error)]
        #[error("syntax error at {line}:{column}")]
        pub struct Syntax { pub line: u32, pub column: u32 }

        #[derive(Debug, Error)]
        #[error("timed out after {0} ms")]
        pub struct Timeout(pub u64);

        #[derive(Debug, Error)]
        #[error("cancelled")]
        pub struct Cancelled;

        #[derive(Debug, Error)]
        #[error(transparent)]
        pub struct Wrapper(#[from] std::io::Error);
    }

    #[test]
    fn test_structs_match_thiserror() {
        same(
            &ours::Syntax { line: 1, column: 2 },
            &theirs::Syntax { line: 1, column: 2 },
        );
        same(&ours::Timeout(5), &theirs::Timeout(5));
        same(&ours::Cancelled, &theirs::Cancelled);
        let io = || std::io::Error::other("x");
        same(&ours::Wrapper::from(io()), &theirs::Wrapper::from(io()));
    }
}

mod generics {
    use super::*;

    both! {
        #[derive(Debug, Error)]
        pub enum E<T, S: std::error::Error + 'static> where T: Clone {
            #[error("value {0}")]
            Value(T),
            #[error("debug {0:?}")]
            Debugged(Vec<T>),
            #[error("failed")]
            Failed(#[source] S),
        }

        #[derive(Debug, Error)]
        #[error("borrowed {text}")]
        pub struct Borrowed<'a> { pub text: &'a str }
    }

    #[test]
    fn test_generics_match_thiserror() {
        same(
            &ours::E::<u8, std::fmt::Error>::Value(3),
            &theirs::E::<u8, std::fmt::Error>::Value(3),
        );
        same(
            &ours::E::<u8, std::fmt::Error>::Debugged(vec![1]),
            &theirs::E::<u8, std::fmt::Error>::Debugged(vec![1]),
        );
        same(
            &ours::E::<u8, std::fmt::Error>::Failed(std::fmt::Error),
            &theirs::E::<u8, std::fmt::Error>::Failed(std::fmt::Error),
        );
        assert_eq!(
            ours::Borrowed { text: "x" }.to_string(),
            theirs::Borrowed { text: "x" }.to_string()
        );
    }
}

mod fmt_path {
    use super::*;

    #[allow(clippy::trivially_copy_pass_by_ref)] // the signature `fmt = path` calls
    fn show(a: &u8, b: &u8, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{a}+{b}")
    }

    both! {
        #[derive(Debug, Error)]
        pub enum E {
            #[error(fmt = show)]
            Pair(u8, u8),
        }
    }

    #[test]
    fn test_fmt_path_matches_thiserror() {
        same(&ours::E::Pair(1, 2), &theirs::E::Pair(1, 2));
    }
}

mod pointers {
    static BYTE: u8 = 7;

    both! {
        #[derive(Debug, Error)]
        pub enum E {
            #[error("[{ptr:p}] [{ptr:?}] [{ptr:>24p}]")]
            Raw { ptr: *const u8 },
            #[error("[{0:p}]")]
            Reference(&'static u8),
        }
    }

    #[test]
    fn test_pointer_flags_match_thiserror() {
        let p: *const u8 = &BYTE;
        assert_eq!(
            ours::E::Raw { ptr: p }.to_string(),
            theirs::E::Raw { ptr: p }.to_string()
        );
        assert_eq!(
            ours::E::Raw { ptr: p }.to_string(),
            format!("[{p:p}] [{p:?}] [{p:>24p}]")
        );
        assert_eq!(
            ours::E::Reference(&BYTE).to_string(),
            theirs::E::Reference(&BYTE).to_string()
        );
    }
}
