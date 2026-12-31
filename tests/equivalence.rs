//! The same types written with `define_errors!` and with `#[derive(Error)]`
//! answer every `ErrorInfo` method, the identity probe, the code constants,
//! and `CATALOG` the same way.

#![allow(dead_code, deprecated)]

use std::time::Duration;

use define_err::{identify, ErrorInfo, Kinds, Location};

pub const BILLING: Kinds = Kinds::project::<0>();

#[derive(Debug)]
pub struct Leaf;
impl std::fmt::Display for Leaf {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("leaf")
    }
}
impl std::error::Error for Leaf {}

mod macro_side {
    use super::*;

    define_err::define_errors! {
        namespace = "DB";
        docs = "https://docs.example.com/errors/{code}";
        retired = [9, 12];

        #[exhaustive]
        pub enum DbError {
            #[code(1, name = TIMEOUT, help = "Raise pool.size or lower the load.")]
            #[category(DeadlineExceeded)]
            #[public("The database is busy. Try again shortly.")]
            #[retry_after(secs = 2)]
            Timeout { after_ms: u64 } => "query timed out after {after_ms} ms",

            #[code(2, help = "Restore the page from a replica, then run a scrub.", title = "Corrupt page")]
            #[category(DataLoss)]
            #[severity(CRITICAL)]
            #[kinds(ERROR | SECURITY)]
            Corrupt { page: u64, #[location] at: Location } => "page {page} failed its checksum",

            #[code(3, help = "The pool closed while the request waited.")]
            #[category(Unavailable)]
            PoolClosed { #[retry_after] wait: Duration } => "connection pool closed",

            #[code(4, name = OLD_QUOTA, help = "Use DB-0010 instead.", deprecated = "2.1.0", replacement = 10)]
            #[category(ResourceExhausted)]
            OldQuota => "quota exceeded",

            #[code(10, help = "Raise the tenant quota or wait for the window to reset.")]
            #[category(ResourceExhausted)]
            #[kinds(BILLING)]
            #[action(Operator)]
            #[severity(22)]
            #[retryable(false)]
            Quota { tenant: u64 } => "tenant {tenant} is over its quota",

            #[category(Internal)]
            Other(#[source] source: Leaf) => "other",

            Wrapped(#[from] inner: std::io::Error) => transparent,

            Plain => "plain",
        }
    }
}

mod derive_side {
    use derive_err::Error;

    use super::*;

    #[derive(Debug, Error)]
    #[namespace("DB")]
    #[docs("https://docs.example.com/errors/{code}")]
    #[retired(9, 12)]
    pub enum DbError {
        #[error("query timed out after {after_ms} ms")]
        #[code(1, name = TIMEOUT, help = "Raise pool.size or lower the load.")]
        #[category(DeadlineExceeded)]
        #[public("The database is busy. Try again shortly.")]
        #[retry_after(secs = 2)]
        Timeout { after_ms: u64 },

        #[error("page {page} failed its checksum")]
        #[code(
            2,
            help = "Restore the page from a replica, then run a scrub.",
            title = "Corrupt page"
        )]
        #[category(DataLoss)]
        #[severity(CRITICAL)]
        #[kinds(ERROR | SECURITY)]
        Corrupt {
            page: u64,
            #[location]
            at: Location,
        },

        #[error("connection pool closed")]
        #[code(3, help = "The pool closed while the request waited.")]
        #[category(Unavailable)]
        PoolClosed {
            #[retry_after]
            wait: Duration,
        },

        #[error("quota exceeded")]
        #[code(4, name = OLD_QUOTA, help = "Use DB-0010 instead.", deprecated = "2.1.0", replacement = 10)]
        #[category(ResourceExhausted)]
        OldQuota,

        #[error("tenant {tenant} is over its quota")]
        #[code(10, help = "Raise the tenant quota or wait for the window to reset.")]
        #[category(ResourceExhausted)]
        #[kinds(BILLING)]
        #[action(Operator)]
        #[severity(22)]
        #[retryable(false)]
        Quota { tenant: u64 },

        #[error("other")]
        #[category(Internal)]
        Other(#[source] Leaf),

        #[error(transparent)]
        Wrapped(#[from] std::io::Error),

        #[error("plain")]
        Plain,
    }
}

fn answers<E: ErrorInfo + 'static>(e: &E) -> String {
    let id = identify(e).map(|i| {
        format!(
            "{:?} {:?} {:?} {:?} {} {}",
            i.code, i.severity, i.category, i.kinds, i.transparent, i.type_name
        )
    });
    format!(
        "display={} code={:?} info={:?} category={:?} severity={:?} kinds={:?} public={:?} help={:?} action={:?} retryable={} retry_after={:?} location={} type_name={} id={:?}",
        e,
        e.code(),
        e.code_info(),
        e.category(),
        e.severity(),
        e.kinds(),
        e.public_message(),
        e.help(),
        e.action(),
        e.is_retryable(),
        e.retry_after(),
        e.location().is_some(),
        e.type_name(),
        id,
    )
}

#[test]
fn test_every_answer_matches_define_errors() {
    use derive_side::DbError as D;
    use macro_side::DbError as M;
    let here = std::panic::Location::caller();
    let io = || std::io::Error::new(std::io::ErrorKind::TimedOut, "slow");
    let same = |m: &M, d: &D| assert_eq!(answers(m), answers(d));
    same(&M::Timeout { after_ms: 5 }, &D::Timeout { after_ms: 5 });
    same(
        &M::Corrupt { page: 3, at: here },
        &D::Corrupt { page: 3, at: here },
    );
    same(
        &M::PoolClosed {
            wait: Duration::from_millis(7),
        },
        &D::PoolClosed {
            wait: Duration::from_millis(7),
        },
    );
    same(&M::OldQuota, &D::OldQuota);
    same(&M::Quota { tenant: 1 }, &D::Quota { tenant: 1 });
    same(&M::Other(Leaf), &D::Other(Leaf));
    same(&M::from(io()), &D::from(io()));
    same(&M::Plain, &D::Plain);
}

#[test]
fn test_constants_and_catalog_match_define_errors() {
    use derive_side::DbError as D;
    use macro_side::DbError as M;
    assert_eq!(M::TIMEOUT, D::TIMEOUT);
    assert_eq!(M::OLD_QUOTA, D::OLD_QUOTA);
    assert_eq!(format!("{:?}", M::CATALOG), format!("{:?}", D::CATALOG));
    assert_eq!(D::CATALOG.len(), 7);
    // Only a written `#[public]` is the owner's text, on both sides.
    let own: Vec<(u32, bool)> = D::CATALOG
        .iter()
        .map(|e| (e.code.number(), e.has_own_public()))
        .collect();
    let theirs: Vec<(u32, bool)> = M::CATALOG
        .iter()
        .map(|e| (e.code.number(), e.has_own_public()))
        .collect();
    assert_eq!(own, theirs);
    assert_eq!(own.iter().filter(|(_, marked)| *marked).count(), 1);
    assert!(D::CATALOG
        .iter()
        .any(|e| e.code == D::TIMEOUT && e.has_own_public()));
}

mod plain_macro {
    define_err::define_errors! {
        #[exhaustive]
        pub enum Simple {
            A { n: u8 } => "a {n}",
            B(x: u8) => "b {x}",
            C => "c",
        }
    }
}

mod plain_derive {
    #[derive(Debug, derive_err::Error)]
    pub enum Simple {
        #[error("a {n}")]
        A { n: u8 },
        #[error("b {0}")]
        B(u8),
        #[error("c")]
        C,
    }
}

#[test]
fn test_a_plain_type_matches_define_errors() {
    use plain_derive::Simple as D;
    use plain_macro::Simple as M;
    assert_eq!(answers(&M::A { n: 1 }), answers(&D::A { n: 1 }));
    assert_eq!(answers(&M::B(2)), answers(&D::B(2)));
    assert_eq!(answers(&M::C), answers(&D::C));
}

mod struct_macro {
    use super::Location;

    define_err::define_errors! {
        namespace = "CFG";
        #[code(7, name = MISSING, help = "Set the key.")]
        #[category(InvalidArgument)]
        pub struct Missing { pub key: &'static str, #[location] pub at: Location } => "missing key {key}";
    }
}

mod struct_derive {
    use super::Location;

    #[derive(Debug, derive_err::Error)]
    #[error("missing key {key}")]
    #[namespace("CFG")]
    #[code(7, name = MISSING, help = "Set the key.")]
    #[category(InvalidArgument)]
    pub struct Missing {
        pub key: &'static str,
        #[location]
        pub at: Location,
    }
}

#[test]
fn test_a_struct_with_a_code_matches_define_errors() {
    let here = std::panic::Location::caller();
    let m = struct_macro::Missing { key: "k", at: here };
    let d = struct_derive::Missing { key: "k", at: here };
    assert_eq!(answers(&m), answers(&d));
    assert_eq!(
        struct_macro::Missing::MISSING,
        struct_derive::Missing::MISSING
    );
    assert_eq!(
        format!("{:?}", struct_macro::Missing::CATALOG),
        format!("{:?}", struct_derive::Missing::CATALOG)
    );
}
