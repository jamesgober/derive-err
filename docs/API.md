<h1 align="center">
    <img width="99" alt="Rust logo" src="https://raw.githubusercontent.com/jamesgober/rust-collection/72baabd71f00e14aa9184efcb16fa3deddda3a0a/assets/rust-logo.svg">
    <br><b>derive-err</b><br>
    <sub><sup>API REFERENCE</sup></sub>
</h1>
<div align="center">
    <sup>
        <a href="../README.md" title="Project Home"><b>HOME</b></a>
        <span>&nbsp;│&nbsp;</span>
        <span>API</span>
        <span>&nbsp;│&nbsp;</span>
        <a href="../dev/PLAN.md" title="Plan"><b>PLAN</b></a>
    </sup>
</div>
<br>

Version 0.2.0. One item: `#[derive(Error)]`. This file lists every attribute it reads and what it generates. The generated items are define-err's, specified in define-err's [`docs/GENERATED-CODE.md`](https://github.com/jamesgober/define-err/blob/main/docs/GENERATED-CODE.md); the types they use (`Code`, `Category`, `Severity`, `Kinds`, `Action`, `CodeInfo`, `ErrorInfo`, `Location`) are documented on [docs.rs/define-err](https://docs.rs/define-err).

<sub>Copyright &copy; 2026 <strong>James Gober</strong>.</sub>

## Table of contents

- [Setup](#setup)
- [What the derive generates](#what-the-derive-generates)
- [Messages](#messages)
- [Sources and `From`](#sources-and-from)
- [Transparent variants](#transparent-variants)
- [Generics](#generics)
- [Codes and the catalog](#codes-and-the-catalog)
- [Metadata](#metadata)
- [Fields with a role](#fields-with-a-role)
- [`#[cfg]`](#cfg)
- [Compile errors](#compile-errors)
- [Differences from thiserror](#differences-from-thiserror)
- [Differences from `define_errors!`](#differences-from-define_errors)

## Setup

```toml
[dependencies]
define-err = "0.12"
derive-err = "0.2"
```

Generated code names `::define_err`, so the deriving crate depends on define-err itself. Each derive-err minor version works with one define-err minor version:

| derive-err | define-err |
|---|---|
| 0.2 | 0.12 |
| 0.1 | 0.11 |

A build that pairs a derive-err line with another define-err line stops with one compile error at the derive. derive-err 0.2's output names `::define_err::__private::DERIVE_ERR_NEEDS_DEFINE_ERR_0_12`, which only a define-err line that accepts that output has, so the error's own words say what is needed. derive-err 0.1 read the version from the build's `Cargo.lock` instead.

## What the derive generates

For an enum or a struct (a struct is one variant):

| Item | When |
|---|---|
| `impl Display` | when any variant has `#[error(...)]`; with none, the type writes its own `Display`, as with thiserror |
| `impl core::error::Error` | always: `source()`, and `description()` returning the identity probe that `define_err::identify` reads |
| `impl From<S>` | one per `#[from]` field, `#[track_caller]` |
| `impl define_err::ErrorInfo` | always |
| code constants and `CATALOG` | when the type has `#[namespace]` |
| a `const _` check | when the type has `#[namespace]` |

The derive never adds attributes to the type and never writes `Debug`: derive it yourself, as with thiserror.

## Messages

| Form | Meaning |
|---|---|
| `#[error("text")]` | the message |
| `#[error("page {page}")]` | a named field |
| `#[error("{0} of {1}")]` | tuple fields by position |
| `#[error("{found:#010x}")]` | any format spec |
| `#[error("{} items", .len)]`, `#[error("{x}", x = .0 + 1)]` | extra arguments; `.field` and `.0` name fields |
| `#[error(transparent)]` | the inner value's message, source, and metadata |
| `#[error(fmt = path)]` | calls `path(&field0, &field1, ..., formatter)` |

A field shown with plain `{field}` is shown through `Display`; a `Path` or `PathBuf` shows through `display()`. Every variant needs an `#[error]` once any variant has one.

## Sources and `From`

```rust
use derive_err::Error;

#[derive(Debug, Error)]
pub enum LoadError {
    #[error("cannot read the file")]
    Io(#[from] std::io::Error),
    #[error("bad number on line {line}")]
    Parse { line: u32, #[source] cause: std::num::ParseIntError },
    #[error("connection lost")]
    Lost { source: Option<std::io::Error> },
}
```

- `#[source]` marks the source field. A field named `source` is the source without the attribute.
- `#[from]` implies `#[source]` and generates `From`. The variant's only other field may be a `#[location]`, which `from` fills with the caller's location.
- A source may be any `E: Error + 'static`, `Option<E>`, `Box<dyn Error>` (with `Send`, `Send + Sync`), or `&'static dyn Error`.

## Transparent variants

`#[error(transparent)]` takes exactly one field (plus an optional `#[location]`). `Display`, `source()`, the probe, and every `ErrorInfo` method come from the inner value; when the inner type has no `ErrorInfo`, the methods answer from the variant's own metadata attributes.

## Generics

Generic types and lifetimes work. Bounds are added where the impls need them: `T: Display` (or `Debug`, `LowerHex`, ...) for a field a message formats, `T: Error + 'static` for a generic source or transparent field, and `Self: Debug + Display` on the `Error` impl.

## Codes and the catalog

On the type:

| Attribute | Meaning |
|---|---|
| `#[namespace("DB")]`, `#[namespace("SVC", width = 5)]` | the codes' namespace: 1 to 6 letters or digits, starting with a letter; width 1 to 8 digits (default 4) |
| `#[docs("https://docs.example.com/errors/{code}")]` | documentation link template; needs `{code}`, `{namespace}`, or `{number}` |
| `#[retired(9, 12)]` | numbers retired and never reused |

On a variant (or a struct):

```text
#[code(n, name = NAME, help = "...", title = "...", deprecated = "since", replacement = n)]
```

Only the number (0 to 16,777,215) and `help` are required; the rest, when written, come in this order. `name = NAME` adds an associated constant `Type::NAME: define_err::Code`, marked `#[deprecated]` when the code is. `Type::CATALOG: &'static [define_err::CodeInfo]` lists one entry per code and one per retired number.

A derive sees one type, so the duplicate check covers that type: no number twice, retired numbers included, and a `replacement` must name another code of the type. Codes shared across types or crates are checked at start-up by `define_err::catalog::Catalog` or `define_err::pack::merge`.

## Metadata

Each is optional, goes on the variant (or the struct), and appears at most once. On an enum they go on the variants; on the enum itself they are a compile error.

| Attribute | Value | Default |
|---|---|---|
| `#[category(Name)]` | a `define_err::Category` variant | `Unknown` |
| `#[severity(NAME)]`, `#[severity(n)]` | `TRACE`, `DEBUG`, `INFO`, `NOTICE`, `WARNING`, `ERROR`, `CRITICAL`, `FATAL`, or 1 to 24 | the category's |
| `#[kinds(A \| B)]` | platform kinds (`ERROR`, `SECURITY`, ...) or project constants from `Kinds::project::<N>()` | `ERROR` |
| `#[public("...")]` | text safe to show a client, at most 512 bytes | the category's |
| `#[action(Name)]` | a `define_err::Action` variant | the category's |
| `#[retryable]`, `#[retryable(false)]` | whether a retry may succeed | the category's |
| `#[retry_after(secs = n)]`, `#[retry_after(ms = n)]` | a fixed retry delay | none |

## Fields with a role

| Attribute | Field type | Effect |
|---|---|---|
| `#[source]` | an error | `source()` returns it |
| `#[from]` | an error | `#[source]`, plus `From` |
| `#[location]` | `define_err::Location` | `ErrorInfo::location()` returns it; `From` fills it |
| `#[retry_after]` | `Duration` or `Option<Duration>` | `ErrorInfo::retry_after()` returns it |

A field takes one role.

## `#[cfg]`

`#[cfg]` on variants and fields works as written: the compiler removes inactive variants and fields before the derive runs, so the generated code covers exactly what is compiled.

## Compile errors

Every mistake is a compile error at the attribute that caused it, reported once, naming the fix: a missing `#[error]`, `#[code]` without `help` or without `#[namespace]`, `#[code]` arguments out of order, a duplicate code number, an unknown replacement, a namespace, width, or severity out of range, a docs template with no placeholder, a metadata attribute written twice or on the enum, two source, `#[location]`, or `#[retry_after]` fields, `#[from]` with other fields, `transparent` with zero or two fields, `#[retry_after(...)]` together with a `#[retry_after]` field, a positional `{0}` mixed with positional arguments on a tuple variant, `#[backtrace]`, and unions.

## Differences from thiserror

- `#[backtrace]` is not supported (`Error::provide` is not stable Rust).
- An `#[error(...)]` on the enum itself, as a default for its variants, is not supported; write one per variant.
- Every type also gets `ErrorInfo`, the probe, and, with `#[namespace]`, codes and a catalog.

## Differences from `define_errors!`

| Topic | `define_errors!` | `#[derive(Error)]` |
|---|---|---|
| `#[non_exhaustive]` | added unless `#[exhaustive]` | left as the user writes it |
| `Debug` | derived unless `#[manual_debug]` | the user derives it |
| `{0}`, generics, lifetimes, `fmt = path` | not supported | supported |
| several types sharing one namespace and one duplicate check | one block | one type per derive; shared codes are checked at start-up |
| header | `namespace = "DB";` lines in the block | `#[namespace("DB")]` attributes on the type |

For any type both accept, the generated `Display`, `source()`, `ErrorInfo` answers, probe, constants, and `CATALOG` are the same; `tests/equivalence.rs` checks it.
