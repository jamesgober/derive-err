<h1 align="center">
    <img width="99" alt="Rust logo" src="https://raw.githubusercontent.com/jamesgober/rust-collection/72baabd71f00e14aa9184efcb16fa3deddda3a0a/assets/rust-logo.svg">
    <br>
    <b>derive-err</b>
    <br>
    <sub><sup>ERROR DERIVE FOR DEFINE-ERR</sup></sub>
</h1>

<div align="center">
    <a href="https://crates.io/crates/derive-err"><img alt="Crates.io" src="https://img.shields.io/crates/v/derive-err"></a>
    <a href="https://crates.io/crates/derive-err"><img alt="Downloads" src="https://img.shields.io/crates/d/derive-err?color=%230099ff"></a>
    <a href="https://docs.rs/derive-err"><img alt="docs.rs" src="https://img.shields.io/docsrs/derive-err"></a>
    <a href="https://github.com/jamesgober/derive-err/actions"><img alt="CI" src="https://github.com/jamesgober/derive-err/actions/workflows/ci.yml/badge.svg"></a>
    <a href="https://github.com/rust-lang/rfcs/blob/master/text/2495-min-rust-version.md"><img alt="MSRV" src="https://img.shields.io/badge/MSRV-1.81%2B-blue"></a>
</div>

<br>

<div align="left">
    <p>
        <strong>derive-err</strong> is <code>#[derive(Error)]</code> for <a href="https://crates.io/crates/define-err">define-err</a>. It reads thiserror's attributes (<code>#[error("...")]</code>, <code>#[source]</code>, <code>#[from]</code>, <code>#[error(transparent)]</code>, <code>{0}</code>, <code>.field</code> arguments, <code>fmt = path</code>, generics and lifetimes) and generates exactly what define-err's <code>define_errors!</code> generates: <code>Display</code>, <code>core::error::Error</code>, <code>From</code>, and <code>define_err::ErrorInfo</code>. A crate on thiserror moves over by changing its imports.
    </p>
    <p>
        Then each extra is one attribute: a stable error code (<code>DB-0042</code>) with help text and a compile-time catalog, a severity, a category that maps to HTTP, gRPC, and exit codes, kind masks, a message safe to show a client, and retry advice.
    </p>
    <p>
        The macro has no dependencies: no <code>syn</code>, no <code>quote</code>, no <code>proc-macro2</code>. Generated code is <code>no_std</code> and names nothing but <code>::core</code> and <code>::define_err</code>.
    </p>
    <br>
    <hr>
    <p>
        <strong>MSRV is 1.81+</strong> (Rust 2021 edition), the same as define-err.
    </p>
    <blockquote>
        <strong>Status: early (<code>0.2.0</code>).</strong> thiserror parity, codes and metadata, and equivalence with <code>define_errors!</code> are in and tested. The attributes are in <a href="./docs/API.md"><code>docs/API.md</code></a>, the design in <a href="./dev/PLAN.md"><code>dev/PLAN.md</code></a>, and the schedule in <a href="./dev/ROADMAP.md"><code>dev/ROADMAP.md</code></a>.
    </blockquote>
</div>

<hr>
<br>

## Installation

Generated code calls define-err, so a crate that derives depends on both:

```toml
[dependencies]
define-err = "0.12"
derive-err = "0.2"
```

Each derive-err line works with one define-err line, because the code it generates is written for that line:

| derive-err | define-err |
|---|---|
| 0.2 | 0.12 |
| 0.1 | 0.11 |

A build that pairs them otherwise stops with one compile error that says which define-err line it needs.

## Quick start

```rust
use derive_err::Error;

#[derive(Debug, Error)]
pub enum LoadError {
    #[error("cannot read {path}")]
    Read { path: std::path::PathBuf, #[source] cause: std::io::Error },

    #[error("bad number on line {0}")]
    Parse(u32),

    #[error(transparent)]
    Other(#[from] std::io::Error),
}
```

With codes and metadata:

```rust
use derive_err::Error;

#[derive(Debug, Error)]
#[namespace("DB")]
#[docs("https://docs.example.com/errors/{code}")]
pub enum DbError {
    #[error("query timed out after {after_ms} ms")]
    #[code(1, name = TIMEOUT, help = "Raise pool.size or lower the load.")]
    #[category(DeadlineExceeded)]
    #[retry_after(secs = 2)]
    Timeout { after_ms: u64 },

    #[error("page {page} failed its checksum")]
    #[code(2, help = "Restore the page from a replica.")]
    #[category(DataLoss)]
    #[severity(CRITICAL)]
    Corrupt { page: u64 },
}

use define_err::ErrorInfo;
let err = DbError::Timeout { after_ms: 30 };
assert_eq!(err.code(), Some(DbError::TIMEOUT));
assert_eq!(err.code().unwrap().to_string(), "DB-0001");
assert_eq!(DbError::CATALOG.len(), 2);
```

## Moving from thiserror

1. In `Cargo.toml`, replace `thiserror` with `define-err` and `derive-err`.
2. Replace `use thiserror::Error;` with `use derive_err::Error;`.
3. Build. `Display`, `source()`, and `From` behave as before; every type also gets `ErrorInfo` and the identity probe.

`#[backtrace]` is the one attribute not supported: `Error::provide` is not stable Rust. The compile error says so.

## Contributing

See <a href="./dev/DIRECTIVES.md"><code>dev/DIRECTIVES.md</code></a>. Before a PR: `cargo fmt --all`, `cargo clippy --all-targets -- -D warnings -W clippy::pedantic`, and `cargo test` must be clean.

<br>

<div id="license">
    <h2>License</h2>
    <p>Licensed under either of</p>
    <ul>
        <li><b>Apache License, Version 2.0</b>: <a href="./LICENSE-APACHE">LICENSE-APACHE</a></li>
        <li><b>MIT License</b>: <a href="./LICENSE-MIT">LICENSE-MIT</a></li>
    </ul>
    <p>at your option.</p>
</div>

<div align="center">
  <h2></h2>
  <sup>COPYRIGHT <small>&copy;</small> 2026 <strong>James Gober.</strong></sup>
</div>
