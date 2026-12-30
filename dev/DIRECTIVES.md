# derive-err - Engineering Directives

> Engineering standards and the definition of done. Read alongside `REPS.md` (root, authoritative), [`PLAN.md`](./PLAN.md) (design and decisions), and [`ROADMAP.md`](./ROADMAP.md) (current phase).

---

## 1. What this is

`derive-err` is `#[derive(Error)]` for define-err: thiserror's attributes in, define-err's generated code out (`PLAN.md` sections 1 to 3).

## 2. Engineering law

- **No dependencies.** `proc_macro` only, in every build. Dev-dependencies are allowed.
- **Generated code is define-err's.** It follows define-err's `docs/GENERATED-CODE.md` item by item, uses only define-err's public items and `__private`, and never calls define-err's internal `macro_rules!` helpers. A change there is a change here first.
- **Absolute paths.** Generated code names `::core` and `::define_err` only and compiles under `#![no_implicit_prelude]` and `#![no_std]`.
- **No panic in the macro.** Malformed input becomes a `compile_error!` at its span. No `unwrap`, `expect`, `panic!`, `todo!`, or `unimplemented!`.
- **One message per mistake**, at the attribute that caused it, naming the fix.
- **No `unsafe`** (`#![forbid(unsafe_code)]`).
- **Deterministic output.** The same input gives the same tokens on every run and platform.
- **Cross-platform.** Linux, macOS, and Windows on x86_64 and aarch64, stable and 1.81, in CI.

## 3. Definition of done

1. `cargo fmt --all -- --check`, `cargo clippy --all-targets -- -D warnings -W clippy::pedantic`, `cargo test`, and `cargo doc --no-deps` (with `RUSTDOCFLAGS=-D warnings`) are clean on stable and 1.81.
2. The compile-fail tests pass on the pinned toolchain (`DERIVE_ERR_UI=1`).
3. The `no_std` fixture in `tests/no_std` builds for the embedded targets.
4. A new attribute or behaviour has a conformance test (against thiserror) or an equivalence test (against `define_errors!`), and a compile-fail case for each mistake it can report.
5. Docs: `docs/API.md` and the changelog updated; every decision in `PLAN.md` section 20.
6. Banned in shipped files: the em-dash character, emoji, and marketing words.
