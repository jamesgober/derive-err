//! # derive-err
//!
//! `#[derive(Error)]` with thiserror's attributes, generating the code
//! [define-err](https://docs.rs/define-err)'s `define_errors!` generates:
//! `Display`, `core::error::Error`, `From`, and `define_err::ErrorInfo`, with
//! optional stable codes, severity, categories, kinds, and a code catalog.
//!
//! ```toml
//! [dependencies]
//! define-err = "0.11"
//! derive-err = "0.1"
//! ```
//!
//! ```
//! use derive_err::Error;
//!
//! #[derive(Debug, Error)]
//! pub enum LoadError {
//!     #[error("cannot read {path}")]
//!     Read { path: std::path::PathBuf, #[source] cause: std::io::Error },
//!     #[error("bad number on line {0}")]
//!     Parse(u32),
//! }
//! ```
//!
//! Generated code names `::define_err` and nothing else, so the crate that
//! derives depends on define-err directly. The attributes and every
//! generated item are documented in `docs/API.md`.

#![forbid(unsafe_code)]
#![allow(clippy::too_many_lines)]
#![deny(missing_docs)]
#![deny(
    clippy::unwrap_used,
    clippy::expect_used,
    clippy::panic,
    clippy::todo,
    clippy::unimplemented
)]

extern crate proc_macro;

mod emit;
mod fmt;
mod lit;
mod model;
mod out;
mod pair;
mod parse;

use proc_macro::TokenStream;

/// The README's examples, run as doctests.
#[cfg(doctest)]
#[doc = include_str!("../README.md")]
struct ReadmeDoctests;

/// Derives `Display`, `core::error::Error`, `From`, and
/// `define_err::ErrorInfo` from thiserror-style attributes, plus define-err's
/// code and metadata attributes. See the crate documentation.
#[proc_macro_derive(
    Error,
    attributes(
        error,
        source,
        from,
        backtrace,
        location,
        retry_after,
        code,
        category,
        severity,
        kinds,
        public,
        action,
        retryable,
        namespace,
        docs,
        retired
    )
)]
pub fn derive_error(input: TokenStream) -> TokenStream {
    if let Some(message) = pair::check() {
        return out::compile_error(proc_macro::Span::call_site(), &message);
    }
    let item = match parse::item(input) {
        Ok(item) => item,
        Err((span, message)) => return out::compile_error(span, &message),
    };
    let model = match model::model(item) {
        Ok(model) => model,
        Err(errors) => {
            return errors
                .iter()
                .flat_map(|(span, message)| out::compile_error(*span, message))
                .collect();
        }
    };
    match emit::emit(&model) {
        Ok(tokens) => tokens,
        Err((span, message)) => out::compile_error(span, &message),
    }
}
