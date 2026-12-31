# derive-err - Plan

> **Crate:** `derive-err` (crates.io), import `derive_err`. **Collection:** the error collection, L2, at `error-collection/derive-err`. **Repository:** github.com/jamesgober/derive-err. **State:** 0.1.0. **Owner:** James Gober. **Read order:** this file, then [`ROADMAP.md`](./ROADMAP.md), then define-err's `docs/GENERATED-CODE.md` (the contract this crate builds against) and `docs/API.md`.

---

## 1. Purpose

`derive-err` is the attribute front end of define-err: `#[derive(Error)]` with thiserror's attributes, generating exactly the code `define_errors!` generates. A crate on thiserror moves to define-err by changing one `use` line and its dependencies, and gains codes, severity, categories, kinds, the catalog, and the identity probe by adding attributes, without rewriting its types into a macro block.

It is not a second error library. Every type, trait, and table it uses is define-err's; it only reads attribute syntax and writes the items `docs/GENERATED-CODE.md` specifies.

## 2. Position in the stack

| | |
|---|---|
| Uses | `proc_macro` only, at compile time. Generated code names `::define_err` and nothing else, so the user's crate depends on define-err directly. |
| Used by | crates migrating from thiserror, and crates that prefer attributes or need what `define_errors!` cannot parse: generic types, lifetimes, `{0}` placeholders, messages computed by a function |
| Pairs with | define-err `>=0.12, <0.13` for derive-err 0.2 (0.11 for 0.1); one define-err minor line per derive-err minor line (GENERATED-CODE.md, "Versioning rule") |

The user writes both dependencies:

```toml
[dependencies]
define-err = "0.12"
derive-err = "0.2"
```

define-err cannot re-export the derive: it has no dependencies in any feature mode (define-err NFR-1), and a proc-macro crate cannot export anything but macros.

## 3. Scope

**In:** `#[derive(Error)]` on enums and structs (named, tuple, unit), with generics and lifetimes; thiserror's attributes (`error`, `source`, `from`, `transparent`, `fmt = path`); define-err's attributes (`location`, `retry_after`, `code`, `category`, `severity`, `kinds`, `public`, `action`, `retryable`) and its header as type attributes (`namespace`, `docs`, `retired`); `#[cfg]` on variants and fields.

**Out, and where it lives:**

| Out | Where |
|---|---|
| A second set of types, traits, or tables | define-err |
| Backtraces (`#[backtrace]`, `Error::provide`) | not on stable Rust; L3 (report-err) carries traces. `#[backtrace]` is a compile error that says so. |
| `#[error_boundary]` and `#[report_errors]` attribute macros | here, after L3's API is settled; P3 for this plan |
| Several types sharing one namespace with one duplicate check | `define_errors!` blocks; across types and crates, `catalog::Catalog` and `pack::merge` at boot |
| `#[non_exhaustive]` and `Debug` | the user writes them, as with thiserror (GENERATED-CODE.md, "Differences between the front ends") |

## 4. Requirements

### 4.1 Functional

| # | Requirement |
|---|---|
| FR-1 | `#[derive(Error)]` generates `Display`, `core::error::Error` (`source()` and the `description()` probe), `From` for each `#[from]` field, and `define_err::ErrorInfo`, as GENERATED-CODE.md specifies for the same input written with `define_errors!`. |
| FR-2 | thiserror's attribute syntax is accepted as written: `#[error("...")]` with implicit field captures, `{0}`, format specs, extra arguments including `.field` and `.0` shorthands, `#[error(transparent)]`, `#[error(fmt = path)]`, `#[source]`, `#[from]`, and a field named `source`. |
| FR-3 | Generic types and lifetimes work. Bounds are added as thiserror adds them: `Display` (or `Debug` for `{:?}`) for a generic field a message shows, `Error + 'static` for a generic source. |
| FR-4 | `Display`, `source()`, and `From` are byte-for-byte the same as thiserror's for every case thiserror accepts (the conformance suite). |
| FR-5 | For any input both front ends accept, every `ErrorInfo` method, the probe, the code constants, and `CATALOG` are identical to `define_errors!`'s (the equivalence suite). |
| FR-6 | Codes and metadata: `#[namespace("DB")]` (with `width = N`), `#[docs("...")]`, `#[retired(9, 12)]` on the type; `#[code(...)]`, `#[category]`, `#[severity]`, `#[kinds]`, `#[public]`, `#[action]`, `#[retryable]`, `#[retry_after(...)]` on variants (or the struct); `#[location]` and `#[retry_after]` fields. The compile-time checks of GENERATED-CODE.md apply, for one type. |
| FR-7 | `#[cfg]` on variants and fields works: the generated code covers exactly the compiled items (D-006). |
| FR-8 | Every mistake is a compile error at the attribute that caused it, naming the fix, reported once. |
| FR-9 | Generated code compiles under `#![no_std]`, `#![no_implicit_prelude]`, `#![forbid(unsafe_code)]`, `#![deny(warnings)]`, `clippy::pedantic`, and `missing_docs` in the user's crate. |

### 4.2 Non-functional

| # | Requirement |
|---|---|
| NFR-1 | No dependencies: `proc_macro` only. No `syn`, `quote`, or `proc-macro2`. Dev-dependencies are allowed. |
| NFR-2 | A clean build of a crate with 20 derived error enums is at least 20% faster than the same crate on thiserror 2, measured as define-err measures it. |
| NFR-3 | MSRV 1.81, edition 2021, the same as define-err. |
| NFR-4 | No `unsafe` (`#![forbid(unsafe_code)]`). |
| NFR-5 | No panic in the macro for any input: malformed input becomes a `compile_error!`, never an ICE-like "proc macro panicked". Fuzzed. |
| NFR-6 | The macro's output for one input is the same on every run and platform (no hash-map order). |

## 5. Standards

The portfolio standard (`REPS.md`) and the library specification standard apply. Adapted here:

- **Performance** is build time: the derive runs at compile time, and generated code runs at define-err's speed by construction (it is the same code).
- **Security**: the input is the user's own source, so the threat is a malformed or hostile token stream crashing or hanging the compiler (T1, T2 below), not data at run time.
- **Concurrency and heavy load**: none of the macro's own; generated code inherits define-err's facade rules.

## 6. Design

### 6.1 Pipeline

```text
TokenStream -> tokens.rs (cursor over token trees)
            -> parse.rs  (item: attrs, vis, name, generics, where, body)
            -> attrs.rs  (thiserror and define-err attributes, validated)
            -> format.rs (format string scan: captures, {0}, specs, `.field` args)
            -> model.rs  (one canonical type: variants, fields, roles, metadata)
            -> emit/*.rs (Display, Error, From, ErrorInfo, constants, CATALOG, checks)
            -> TokenStream (built with proc_macro's own types)
```

Errors are collected as `(Span, message)` and emitted as `::core::compile_error!` invocations with that span, so every mistake shows at its source.

### 6.2 Parsing without syn

The parser reads only what it needs, with token trees as the unit:

- Attributes: `#` `[...]`. Helper attributes are read; all others are left on the item (the derive does not re-emit the item).
- Visibility, the name, and generics: `<` ... `>` is not a token group, so the parser tracks angle depth, treating `->` as one token and `>>` as two closes. Lifetimes, type and const parameters, defaults, and bounds are kept as token sequences and re-emitted in two forms: `impl<params with bounds>` and `Type<names>`.
- A field type is every token up to a `,` at angle depth 0. Types are never interpreted, only copied, except to recognize a generic parameter used inside them (for bound inference).
- String literals are decoded from their source text (normal and raw strings, every escape), because `proc_macro::Literal` exposes no value on stable.

### 6.3 Format strings

The scan follows `core::fmt`'s grammar: `{{` and `}}` are escapes; a placeholder is `{` argument `:` spec `}`. The argument is empty (next positional), an integer, or an identifier. thiserror's rules apply:

- An integer `N` names tuple field `N` and is rewritten to the field's binding name (`__define_err_N`).
- An identifier names a field when one has that name (raw identifiers matched without `r#`), else a named extra argument or a variable in scope, as `format!` resolves it.
- Empty placeholders take the extra arguments in order.
- In extra arguments, a leading `.ident` or `.N` is rewritten to the field's binding.

The scan yields which fields the message shows, with `Display` or `Debug`, for bound inference (FR-3).

### 6.4 Generated code

Exactly GENERATED-CODE.md, with `$crate` written `::define_err`, and the three differences that document lists. For generic types, each impl carries the type's generics and where clause plus the inferred bounds. `From` impls for a generic source carry the type's generics.

A derive sees one type, so the "block" of `define_errors!` is that type: the duplicate check, the retired numbers, and `CATALOG` cover it alone. Codes across types and crates are checked at boot by `catalog::Catalog::new` or `pack::merge`.

### 6.5 Checks and their messages

define-err's const checks panic with texts that start "define_errors!:". The derive checks every rule itself first (namespace, width, number range, duplicates, replacements, docs placeholders, severity range, name length and ASCII, public message length) and reports each at its attribute in its own words (D-007). The const checks stay in the output as a second line, so they only fire if the two ever disagree.

## 7. Attributes

### 7.1 On the type

| Attribute | Meaning |
|---|---|
| `#[namespace("DB")]`, `#[namespace("SVC", width = 5)]` | the codes' namespace; required when any variant has `#[code]` |
| `#[docs("https://.../{code}")]` | the documentation link template |
| `#[retired(9, 12)]` | numbers never reused |
| `#[error(...)]` on a struct | its message, as with thiserror |
| metadata on a struct | as on a variant |

Metadata on an enum itself is a compile error, as with `define_errors!`.

### 7.2 On variants

`#[error("...")]`, `#[error("...", args)]`, `#[error(transparent)]`, `#[error(fmt = path)]` (the path is called as `path(&self_fields..., f)` with thiserror's signature), and the metadata of define-err's API.md "Metadata attributes", with the same spelling: `#[code(n, name = NAME, help = "...", title = "...", deprecated = "...", replacement = n)]`, `#[category(Name)]`, `#[severity(NAME)]` or `#[severity(n)]`, `#[kinds(A | B)]`, `#[public("...")]`, `#[action(Name)]`, `#[retryable]` or `#[retryable(false)]`, `#[retry_after(secs = n)]` or `#[retry_after(ms = n)]`.

### 7.3 On fields

`#[source]`, `#[from]` (implies `#[source]`), `#[location]` (type `define_err::Location`), `#[retry_after]` (type `Duration` or `Option<Duration>`). `#[cfg]` on variants and fields needs nothing from the derive: the compiler removes inactive items before a derive runs (D-006).

## 8. API

| Id | Item | Tier | Grade | Version |
|---|---|---|---|---|
| L2-01 | `#[derive(Error)]` on enums and structs, `Display` from `#[error]`, implicit captures, `{0}`, specs, extra arguments | 1 | P0 | 0.1 |
| L2-02 | `#[source]`, `#[from]`, field named `source`, `Option` and boxed sources | 1 | P0 | 0.1 |
| L2-03 | `#[error(transparent)]` | 1 | P0 | 0.1 |
| L2-04 | Generics and lifetimes with inferred bounds | 1 | P1 | 0.1 |
| L2-05 | `#[error(fmt = path)]` | 2 | P1 | 0.1 |
| L2-06 | `description()` probe and `ErrorInfo` (type name, location) | 2 | P0 | 0.1 |
| L2-07 | `#[location]` | 2 | P1 | 0.1 |
| L2-08 | Codes, header attributes, `CATALOG`, code constants, compile-time checks | 2 | P0 | 0.1 |
| L2-09 | Metadata attributes and `#[retry_after]` fields | 2 | P0 | 0.1 |
| L2-10 | `#[cfg]` on variants and fields (by the compiler, D-006) | 2 | P1 | 0.1 |
| L2-11 | `#[backtrace]` rejected with a message | 2 | P2 | 0.1 |
| L2-12 | `#[error_boundary]`, `#[report_errors]` | 2 | P3 | after L3 settles |

## 9. Parity

| Feature | thiserror 2 | define_errors! | derive-err |
|---|---|---|---|
| attribute syntax | yes | no (macro block) | yes |
| `{0}` placeholders | yes | no | yes |
| generics, lifetimes | yes | no | yes |
| `fmt = path` | yes | no | yes |
| backtrace | nightly | no | no (L3) |
| codes, severity, categories, kinds, catalog, probe | no | yes | yes |
| proc macro dependencies | syn, quote, proc-macro2 | none (no proc macro) | none |

## 10. Security

| # | Threat | Defence | Test | Cost |
|---|---|---|---|---|
| T1 | A malformed token stream makes the macro panic, which rustc reports as an internal failure and hides the real mistake | every parse step returns a `Result`; `#![deny(clippy::unwrap_used, clippy::expect_used, clippy::panic, clippy::todo, clippy::unimplemented)]`; slices are taken only at boundaries found by `find` or checked by `get`; malformed input becomes `compile_error!` | fuzz the parser with random token trees; compile-fail tests | none |
| T2 | Deep nesting or a huge input exhausts the stack or time | the parser is iterative over token trees and never recurses on user nesting depth except through group boundaries it copies without inspecting | a 10,000-variant enum and deeply nested types in tests | linear |
| T3 | Generated code changes meaning when the user defines items named like core ones | absolute paths only; `tests/no_prelude.rs` with shadowing names | test | none |
| T4 | A message or attribute text reaches generated code as tokens instead of a literal | strings are re-emitted only as literals, never parsed as code; extra arguments are copied as the user wrote them | test | none |

## 11. Performance

| Target | Measured how |
|---|---|
| clean build of 20 derived enums at least 20% faster than thiserror 2 | `cargo build` from clean, 10 runs, median, Windows and Linux, on a quiet slot |
| incremental rebuild after editing one message no slower than thiserror | same |
| a 500-variant enum derives in under 1 s | total build-time delta |

Generated code is define-err's, so its run-time figures are define-err's `docs/PERFORMANCE.md`.

## 12. Testing

- **Conformance with thiserror** (`tests/conformance.rs`): every case of define-err's conformance suite, plus `{0}`, generics, lifetimes, and `fmt = path`, written with thiserror and with derive-err; `Display` and the `source()` chain must be identical.
- **Equivalence with `define_errors!`** (`tests/equivalence.rs`): each metadata case written both ways; every `ErrorInfo` method, `identify`, the code constants, and `CATALOG` compared field by field.
- **Compile-fail** (`tests/ui/`, trybuild): one case per error the macro reports, with the expected message.
- **No prelude** (`tests/no_prelude.rs`): generated code under `#![no_implicit_prelude]` with shadowing names.
- **`no_std`**: a fixture crate built for `thumbv7em-none-eabihf`.
- **Fuzz**: the parser over random token streams, no panic (T1).
- **Edge cases**: empty enums, zero-field and empty-brace variants, raw identifiers, `r#type` fields, keywords as tuple binding positions, `{{` and `}}`, nested generics with `->` and `>>`, where clauses, const generics, lifetimes in source types, `Box<dyn Error + Send + Sync + 'a>`, doc comments and attributes on fields, a variant named `Self`-like names, a struct with a `source` field that is not an error (compile error).

## 13. Documentation

README (install, one example, the migration from thiserror in three steps), `docs/API.md` (every attribute with an example), `docs/MIGRATION.md` (from thiserror: what changes, what does not), `CHANGELOG.md`, release notes per version.

## 14. Versions

See [`ROADMAP.md`](./ROADMAP.md).

## 15. Release routine

As define-err's: branch, PR, green CI on every platform, squash-merge, version strings, changelog, release notes, lightweight tag, GitHub release (pre-release for 0.x), `cargo publish --dry-run`, `cargo publish`, check crates.io and docs.rs. 1.0.0 only with James's go.

## 16. Definition of done for 1.0

Every P0 to P2 item implemented and tested; the conformance and equivalence suites pass against define-err 1.0; fuzzed with no open finding; build-time target met or a reviewed reason; CI green on Linux, macOS, Windows, x86_64 and aarch64, stable and 1.81; documents complete with no banned words.

## 17. Open items

| # | Item | State |
|---|---|---|
| O-1 | The "define_errors!:" prefix in define-err's const-check panics, which derive users see | closed by D-007: the derive checks every rule first, at the attribute |
| O-3 | `{field:p}`: thiserror and this crate format the field's own pointer value; `define_errors!` formats the address of the field | a define-err fix before its 1.0 (reported there) |
| O-4 | Nothing stops a build pairing derive-err with a define-err minor line it does not support; the user sees errors inside generated code | a version marker in `__private` that generated code names, proposed for define-err 0.12 |
| O-2 | Whether define-err's `__private` grows helpers that only this crate needs (for example a bound helper for generic sources) | decided per case, always added to GENERATED-CODE.md first |

## 18. References

define-err's `docs/GENERATED-CODE.md` and `docs/API.md`; thiserror 2.0.27's attribute grammar and test suite (reference behaviour for FR-4); `core::fmt`'s format string grammar.

## 20. Decisions

| # | Date | Decision | Reason |
|---|---|---|---|
| D-001 | 2026-12-30 | No dependencies: `proc_macro` only, with a hand-written parser and token builder. | Build time is define-err's lead over thiserror (66% faster clean build), and syn would give most of it back; the collection was planned with a hand-written parser from the start. The macro reads only derive input, so the parser needs items, attributes, generics, and token trees, not Rust's whole grammar. |
| D-002 | 2026-12-30 | Generated code is GENERATED-CODE.md's, using define-err's public items and `__private` only; this crate never calls define-err's internal `macro_rules!` emitters. | `__private` is versioned for this crate; the internal macros are not, and they cannot express generics. Equivalence tests hold the two emitters to the same output behaviour. |
| D-003 | 2026-12-30 | The user depends on both crates; generated code names `::define_err`. | define-err has no dependencies in any mode, so it cannot re-export the derive, and a proc-macro crate exports macros only. |
| D-004 | 2026-12-30 | One derived type is one block: its own duplicate check, retired numbers, and `CATALOG`. Header attributes go on the type. | A derive sees one item. Codes across types and crates are checked at boot by define-err's catalog and packs. |
| D-005 | 2026-12-30 | `#[backtrace]` is a compile error that points at report-err. | `Error::provide` is not stable; silently ignoring the attribute would drop a trace the user asked for. |
| D-006 | 2026-12-30 | `#[cfg]` on variants and fields is left to the compiler; the derive copies no `cfg`. | rustc strips inactive variants and fields from a derive's input, so the generated code covers exactly the compiled items. `define_errors!` must copy `cfg` because it is not a derive. |
| D-007 | 2026-12-30 | The derive checks every code and metadata rule itself and reports at the attribute's span; define-err's const checks stay as a second line. | A span on the attribute beats a const-evaluation panic at the derive, and the message needs no "define_errors!:" prefix. |
| D-008 | 2026-12-30 | Placeholders that name fields become named arguments (`{page}` to `{__define_err_display_page}`), thiserror's scheme; `{x:p}` passes `*x`. | Separate names keep `{x}` (shown through `display()` for paths) and `{x:?}` apart, `{0}` works, `r#type` fields work, and `:p` prints the field's own pointer as thiserror does. |
| D-009 | 2026-12-30 | 0.1.0 ships codes and metadata, not only thiserror parity; the roadmap's 0.1 and 0.2 are one release. | Both were built and tested together, and the equivalence suite needs the metadata. |
| D-010 | 2026-12-30 | The compile-fail snapshots are pinned to Rust 1.101 and run in their own CI job with `DERIVE_ERR_UI=1`. | rustc's wording changes between releases; define-err does the same. |
| D-011 | 2026-12-30 | 0.1.1 refuses a define-err line other than 0.11 by reading the build's `Cargo.lock` (the nearest above `CARGO_MANIFEST_DIR`), with a compile error that names both versions; no lock, no check. From derive-err 0.2 the check is define-err 0.12's marker, named by the generated code, and the lock is not read. | define-err 0.11 has no item generated code could name for the purpose, and the alternative, a real dependency on define-err, compiles define-err again for the host and leaves 0.1.0 as a resolve fallback. Reading the lock costs one file read per derive. A lock packaged inside a published dependency describes a build of that dependency with the same pairing, so it cannot refuse a correct build. |
| D-012 | 2026-12-30 | 0.2.0 pairs with define-err 0.12: the output names define-err's marker `__private::DERIVE_ERR_NEEDS_DEFINE_ERR_0_12` once per derive, and the 0.1.1 lock check is removed (D-011). Catalog entries call `with_public` only for a written `#[public]`, following define-err D-110. | The marker makes the guard part of the generated code, with no file read and no state outside the token stream; with any line that lacks it, the build stops with one E0425 whose name says what is needed (checked against define-err 0.11). The equivalence suite compares `has_own_public` entry by entry with `define_errors!`. |
