# derive-err - Roadmap

> The version plan of [`PLAN.md`](./PLAN.md). Work only on the current phase. Each version ends in a release; 1.0.0 only with James's go.

## 0.1.0 - thiserror parity, codes, and metadata (D-009)

- [x] The parser: attributes, visibility, generics with angle depth, where clauses, enum and struct bodies (PLAN 6.2).
- [x] String literals decoded from source text, every escape and raw form.
- [x] The format-string scan: captures, `{0}`, specs, `.field` and `.0` in extra arguments (6.3).
- [x] `Display`, `Error` (`source`, the probe), `From`, `ErrorInfo` for enums and structs (L2-01 to L2-03, L2-06, L2-07).
- [x] Generics and lifetimes with inferred bounds (L2-04); `fmt = path` (L2-05); `#[backtrace]` refused (L2-11).
- [x] Header attributes, `#[code]`, code constants, `CATALOG`, checks (L2-08); metadata and `#[retry_after]` fields (L2-09); `#[cfg]` (L2-10, D-006).
- [x] Compile errors at the attribute that caused them, with trybuild cases (FR-8).
- [x] Conformance with thiserror (FR-4) and equivalence with `define_errors!` (FR-5).
- [x] No-prelude, pedantic, and `no_std` checks (FR-9).
- [x] CI on Linux, macOS, Windows, x86_64 and aarch64, stable and 1.81; first publish.

## 0.2.0 - define-err 0.12 (D-012)

- [x] `with_public` only for a written `#[public]`; `has_own_public` equal to `define_errors!` entry by entry.
- [x] The pairing guard through define-err's marker; `{ptr:p}` tested beside thiserror.

## 0.3.0 - hardening

- [ ] Fuzz the parser; no panic for any token stream (NFR-5).
- [ ] The remaining edge cases of PLAN 12 (empty enums, discriminants, const generics, where clauses with `->`, 10,000 variants).
- [ ] Build-time measurement against thiserror on a quiet slot (NFR-2).
- [ ] Migrate one real crate from thiserror.
- [ ] O-3 and O-4, with define-err.

## Before 1.0

- [ ] Built and tested against define-err 1.0's contract; anything this crate shows to be wrong in define-err is fixed there first.
- [ ] Two weeks with no change to the attribute grammar.
- [ ] James's go.
