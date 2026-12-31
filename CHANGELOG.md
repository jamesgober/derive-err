# Changelog

All notable changes to this project are recorded here. The format follows [Keep a Changelog](https://keepachangelog.com/en/1.1.0/), and the project follows [Semantic Versioning](https://semver.org/).

## [Unreleased]

## [0.2.0] - 2026-12-30

Works with define-err 0.12.

### Changed

- A catalog entry marks its public text as the owner's
  (`CodeInfo::has_own_public`) only for a written `#[public("...")]`; the
  category's default text is never marked, as with `define_errors!`.
- A wrong pairing is caught by define-err's marker: the generated code names
  `define_err::__private::DERIVE_ERR_NEEDS_DEFINE_ERR_0_12`, so a build with
  another define-err line stops with one error that says what it needs. The
  `Cargo.lock` check of 0.1.1 is gone.

### Added

- Pointer formatting (`{ptr:p}`) is tested beside thiserror, and
  `has_own_public` beside `define_errors!`.

## [0.1.1] - 2026-12-30

### Added

- A build that pairs derive-err 0.1 with a define-err line other than 0.11 stops with one compile error that names both versions, read from the build's `Cargo.lock`.
- The README states which define-err line each derive-err line works with.
- CI runs `cargo audit` and `cargo deny check`.

## [0.1.0] - 2026-12-30

### Added

- `#[derive(Error)]` on enums and structs: `Display` from `#[error("...")]` with field captures, `{0}`, format specs, and extra arguments with `.field` and `.0`; `#[error(transparent)]`; `#[error(fmt = path)]`.
- `core::error::Error` with `source()` from `#[source]`, `#[from]`, or a field named `source`, and the identity probe in `description()`.
- `From` for each `#[from]` field, filling a `#[location]` field with the caller's location.
- `define_err::ErrorInfo` for every type.
- Generic types and lifetimes, with the bounds each impl needs inferred.
- Codes and metadata: `#[namespace]`, `#[docs]`, `#[retired]` on the type; `#[code]`, `#[category]`, `#[severity]`, `#[kinds]`, `#[public]`, `#[action]`, `#[retryable]`, `#[retry_after]` on variants; `#[location]` and `#[retry_after]` fields; code constants and `CATALOG`.
- Compile errors at the attribute that caused them, one per mistake.
- Tests: conformance with thiserror, equivalence with define-err's `define_errors!`, compile-fail cases, generated code under `#![no_implicit_prelude]` and `clippy::pedantic`, and a `no_std` build for embedded targets.

Works with define-err 0.11.

[Unreleased]: https://github.com/jamesgober/derive-err/compare/v0.2.0...HEAD
[0.2.0]: https://github.com/jamesgober/derive-err/compare/v0.1.1...v0.2.0
[0.1.1]: https://github.com/jamesgober/derive-err/compare/v0.1.0...v0.1.1
[0.1.0]: https://github.com/jamesgober/derive-err/releases/tag/v0.1.0
