//! The generated items, as define-err's `docs/GENERATED-CODE.md` specifies
//! them, with `::define_err` for `$crate`. A derive sees one type, so the
//! type is its own block: its own duplicate check, retired numbers, and
//! `CATALOG`.

use core::fmt::Write as _;

use proc_macro::{TokenStream, TokenTree};

use crate::fmt::{self, Value};
use crate::model::{FieldInfo, Message, Model, Role, VariantInfo};
use crate::out::Out;
use crate::parse::{Result, Style};

const DE: &str = "::define_err";
const NONE: &str = "::core::option::Option::None";
const SOME: &str = "::core::option::Option::Some";

struct Ctx<'a> {
    m: &'a Model,
    /// No namespace, no metadata, nothing transparent: the trait defaults
    /// answer every method but `type_name`, `location`, and `retry_after`.
    plain: bool,
    /// The namespace as a never-failing `const` expression.
    ns: String,
}

pub(crate) fn emit(m: &Model) -> Result<TokenStream> {
    let plain = m.header.namespace.is_none()
        && m.variants
            .iter()
            .all(|v| v.meta.is_empty() && !matches!(v.message, Message::Transparent));
    let ns = match &m.header.namespace {
        Some((text, width, _)) => {
            format!("{DE}::__private::namespace_or_placeholder(\"{text}\", {width})")
        }
        None => format!("{DE}::__private::namespace_or_placeholder(\"A\", 4)"),
    };
    let cx = Ctx { m, plain, ns };
    let mut o = Out::new();
    // The define-err line this output is written for: with any line that
    // lacks the marker, the one error names it.
    o.s(&format!(
        "const _: () = {DE}::__private::DERIVE_ERR_NEEDS_DEFINE_ERR_0_12;"
    ));
    if m.has_display {
        display(&cx, &mut o)?;
    }
    error(&cx, &mut o);
    info(&cx, &mut o);
    for v in &m.variants {
        from(&cx, &mut o, v);
    }
    if m.header.namespace.is_some() {
        inherent(&cx, &mut o);
        checks(&cx, &mut o);
    }
    Ok(o.finish())
}

// ---------------------------------------------------------------------------
// Shared pieces

/// `#[allow(deprecated)] impl<...> TRAIT for Name<...> where ... { body }`.
fn impl_block(
    cx: &Ctx,
    o: &mut Out,
    tr: &TokenStream,
    extra: &[TokenStream],
    body: impl FnOnce(&mut Out),
) {
    let g = &cx.m.generics;
    o.s("#[allow(deprecated)] impl");
    if !g.is_empty() {
        o.punct('<');
        for (i, p) in g.params.iter().enumerate() {
            if i > 0 {
                o.punct(',');
            }
            o.trees(&p.decl);
        }
        o.punct('>');
    }
    if !tr.is_empty() {
        o.ts(tr).ident("for");
    }
    o.tree(TokenTree::Ident(cx.m.name.clone()));
    if !g.is_empty() {
        o.punct('<');
        for (i, p) in g.params.iter().enumerate() {
            if i > 0 {
                o.punct(',');
            }
            o.trees(&p.usage);
        }
        o.punct('>');
    }
    if !g.where_preds.is_empty() || !extra.is_empty() {
        o.ident("where");
        for pred in &g.where_preds {
            o.trees(pred).punct(',');
        }
        for pred in extra {
            o.ts(pred).punct(',');
        }
    }
    o.brace(body);
}

/// `Self::V { ref a, .. }`, `Self::V(ref __define_err_0, ..)`, `Self::V`; or
/// `Self::V { .. }` when nothing is bound.
fn pattern(cx: &Ctx, o: &mut Out, v: &VariantInfo, bind: bool) {
    if cx.m.is_enum {
        o.s("Self::").tree(TokenTree::Ident(v.name.clone()));
    } else {
        o.ident("Self");
    }
    if !bind {
        o.s("{ .. }");
        return;
    }
    match v.style {
        Style::Unit => {}
        Style::Named => {
            o.brace(|o| {
                for f in &v.fields {
                    o.ident("ref")
                        .tree(TokenTree::Ident(f.binding.clone()))
                        .punct(',');
                }
            });
        }
        Style::Tuple => {
            o.paren(|o| {
                for f in &v.fields {
                    o.ident("ref")
                        .tree(TokenTree::Ident(f.binding.clone()))
                        .punct(',');
                }
            });
        }
    }
}

/// `match *self { arms }` with every field bound.
fn match_self(cx: &Ctx, o: &mut Out, mut arm: impl FnMut(&mut Out, &VariantInfo)) {
    o.s("#[allow(unused_variables)] match *self");
    o.brace(|o| {
        for v in &cx.m.variants {
            pattern(cx, o, v, true);
            o.s("=>");
            arm(o, v);
            o.punct(',');
        }
    });
}

/// `"Type::Variant"` (or `"Type"`), as `define_errors!` spells it.
fn type_name(cx: &Ctx, o: &mut Out, v: &VariantInfo) {
    if cx.m.is_enum {
        o.s("::core::concat!");
        o.paren(|o| {
            o.s("::core::stringify!").paren(|o| {
                o.tree(TokenTree::Ident(cx.m.name.clone()));
            });
            o.s(", \"::\", ::core::stringify!").paren(|o| {
                o.tree(TokenTree::Ident(v.name.clone()));
            });
        });
    } else {
        o.s("::core::stringify!").paren(|o| {
            o.tree(TokenTree::Ident(cx.m.name.clone()));
        });
    }
}

fn path(text: &str) -> TokenStream {
    let mut o = Out::new();
    o.s(text);
    o.finish()
}

fn binding(f: &FieldInfo) -> TokenTree {
    TokenTree::Ident(f.binding.clone())
}

fn field(v: &VariantInfo, role: Role) -> Option<&FieldInfo> {
    v.fields.iter().find(|f| f.role == role)
}

/// The inner field of a transparent variant.
fn inner(v: &VariantInfo) -> Option<&FieldInfo> {
    if matches!(v.message, Message::Transparent) {
        v.fields.iter().find(|f| f.role != Role::Location)
    } else {
        None
    }
}

/// `TY: BOUND` for a field whose type uses a type parameter.
fn bound(cx: &Ctx, preds: &mut Vec<TokenStream>, ty: &[TokenTree], tr: &str) {
    if cx.m.generics.has_type_param(ty) {
        let mut o = Out::new();
        o.trees(ty).punct(':').s(tr);
        let pred = o.finish();
        let text = pred.to_string();
        if !preds.iter().any(|p| p.to_string() == text) {
            preds.push(pred);
        }
    }
}

/// `Option<T>` gives `T`; any other type itself.
fn unoption(ty: &[TokenTree]) -> &[TokenTree] {
    match ty {
        [TokenTree::Ident(i), TokenTree::Punct(open), rest @ .., TokenTree::Punct(close)]
            if i.to_string() == "Option" && open.as_char() == '<' && close.as_char() == '>' =>
        {
            rest
        }
        _ => ty,
    }
}

// ---------------------------------------------------------------------------
// G2: Display

fn display(cx: &Ctx, o: &mut Out) -> Result<()> {
    let container = if cx.m.is_enum {
        "tuple variant"
    } else {
        "tuple struct"
    };
    let mut messages = Vec::new();
    let mut preds = Vec::new();
    for v in &cx.m.variants {
        let msg = match &v.message {
            Message::Text { lit, value, args } => {
                let msg = fmt::expand(lit, value, args, &v.fields, container)?;
                for (index, tr) in &msg.bounds {
                    if let Some(f) = v.fields.get(*index) {
                        bound(cx, &mut preds, &f.ty, tr.path());
                    }
                }
                Some(msg)
            }
            Message::Transparent => {
                if let Some(f) = inner(v) {
                    bound(cx, &mut preds, &f.ty, "::core::fmt::Display");
                }
                None
            }
            _ => None,
        };
        messages.push(msg);
    }
    impl_block(cx, o, &path("::core::fmt::Display"), &preds, |o| {
        o.s(
            "fn fmt(&self, __define_err_f: &mut ::core::fmt::Formatter<'_>) -> ::core::fmt::Result",
        );
        o.brace(|o| {
            o.s("#[allow(unused_imports)] use ::define_err::__private::{ShownViaAny as _, ShownViaPath as _};");
            let mut i = 0;
            match_self(cx, o, |o, v| {
                let msg = messages.get(i).and_then(Option::as_ref);
                i += 1;
                match (&v.message, msg) {
                    (Message::Text { .. }, Some(msg)) => {
                        o.s("::core::write!").paren(|o| {
                            o.s("__define_err_f,").tree(TokenTree::Literal(msg.lit.clone())).trees(&msg.args);
                            for (name, value) in &msg.named {
                                o.punct(',').ident(name).punct('=');
                                match value {
                                    Value::Shown(index) => {
                                        o.paren(|o| {
                                            o.s("&&::define_err::__private::Wrap").paren(|o| {
                                                if let Some(f) = v.fields.get(*index) {
                                                    o.tree(binding(f));
                                                }
                                            });
                                        });
                                        o.s(".__define_err_shown()");
                                    }
                                    Value::Plain(index) => {
                                        if let Some(f) = v.fields.get(*index) {
                                            o.tree(binding(f));
                                        }
                                    }
                                    Value::Pointer(index) => {
                                        if let Some(f) = v.fields.get(*index) {
                                            o.punct('*').tree(binding(f));
                                        }
                                    }
                                }
                            }
                        });
                    }
                    (Message::Transparent, _) => {
                        o.s("::core::fmt::Display::fmt").paren(|o| {
                            if let Some(f) = inner(v) {
                                o.tree(binding(f));
                            }
                            o.s(", __define_err_f");
                        });
                    }
                    (Message::Fmt(path), _) => {
                        o.trees(path).paren(|o| {
                            for f in &v.fields {
                                o.tree(binding(f)).punct(',');
                            }
                            o.s("__define_err_f");
                        });
                    }
                    _ => {
                        o.s("::core::result::Result::Ok(())");
                    }
                }
            });
        });
    });
    Ok(())
}

// ---------------------------------------------------------------------------
// G3: Error

fn error(cx: &Ctx, o: &mut Out) {
    let mut preds = Vec::new();
    if !cx.m.generics.is_empty() {
        let mut p = Out::new();
        p.s("Self: ::core::fmt::Debug + ::core::fmt::Display");
        preds.push(p.finish());
    }
    for v in &cx.m.variants {
        if let Some(f) = inner(v) {
            bound(cx, &mut preds, &f.ty, "::core::error::Error + 'static");
        } else if let Some(f) = field(v, Role::Source) {
            bound(
                cx,
                &mut preds,
                unoption(&f.ty),
                "::core::error::Error + 'static",
            );
        }
    }
    impl_block(cx, o, &path("::core::error::Error"), &preds, |o| {
        o.s("fn source(&self) -> ::core::option::Option<&(dyn ::core::error::Error + 'static)>");
        o.brace(|o| {
            match_self(cx, o, |o, v| {
                if let Some(f) = inner(v) {
                    o.s("::define_err::__private::forward_source!").paren(|o| {
                        o.tree(binding(f));
                    });
                } else if let Some(f) = field(v, Role::Source) {
                    o.s("::define_err::__private::source_of!").paren(|o| {
                        o.tree(binding(f));
                    });
                } else {
                    o.s(NONE);
                }
            });
        });
        o.s("fn description(&self) -> &str");
        o.brace(|o| {
            if cx.plain {
                o.s("match *self");
                o.brace(|o| {
                    for v in &cx.m.variants {
                        pattern(cx, o, v, false);
                        o.s("=> ::core::concat!").paren(|o| {
                            o.s("\"\\0DE1xxxxxxxxxxxxxxxx1102000000000000000100|\",");
                            type_name(cx, o, v);
                        });
                        o.punct(',');
                    }
                });
            } else {
                match_self(cx, o, |o, v| {
                    if let Some(f) = inner(v) {
                        o.s("::define_err::__private::forward_probe").paren(|o| {
                            o.s("::define_err::__private::description_of!").paren(|o| {
                                o.tree(binding(f));
                            });
                            o.punct(',');
                            probe(cx, o, v, true);
                        });
                    } else {
                        probe(cx, o, v, false);
                    }
                });
            }
        });
    });
    if cx.plain {
        o.s("const _: () = ::define_err::__private::check_names")
            .paren(|o| {
                o.punct('&').bracket(|o| {
                    for v in &cx.m.variants {
                        type_name(cx, o, v);
                        o.punct(',');
                    }
                });
            });
        o.punct(';');
    }
}

/// A variant's own probe string, built in `const` items.
fn probe(cx: &Ctx, o: &mut Out, v: &VariantInfo, transparent: bool) {
    o.brace(|o| {
        o.s("const __DEFINE_ERR_PUBLIC: ::core::option::Option<&str> =");
        match &v.meta.public {
            Some(l) => {
                o.s(SOME).paren(|o| {
                    o.tree(TokenTree::Literal(l.clone()));
                });
            }
            None => {
                o.s(NONE);
            }
        }
        o.s("; const __DEFINE_ERR_LEN: usize = ::define_err::__private::probe_len").paren(|o| {
            type_name(cx, o, v);
            o.s(", __DEFINE_ERR_PUBLIC");
        });
        o.s("; const __DEFINE_ERR_PROBE: &::define_err::__private::ProbeBuf<__DEFINE_ERR_LEN> = &::define_err::__private::ProbeBuf::new");
        o.paren(|o| {
            match &v.meta.code {
                Some(code) => {
                    o.s(SOME).paren(|o| {
                        o.s("::define_err::Code::as_u64").paren(|o| code_value(cx, o, code.number));
                    });
                }
                None => {
                    o.s(NONE);
                }
            }
            o.s(", ::define_err::Severity::get").paren(|o| severity(o, v));
            o.s(", ::define_err::Category::grpc_code").paren(|o| category(o, v));
            o.s(", ::define_err::Kinds::bits").paren(|o| kinds(o, v));
            o.s(if transparent { ", true," } else { ", false," });
            type_name(cx, o, v);
        });
        o.s("; const __DEFINE_ERR_TEXT: &str = __DEFINE_ERR_PROBE.as_str(); __DEFINE_ERR_TEXT");
    });
}

// ---------------------------------------------------------------------------
// Metadata values: the variant's own, or the category's default.

fn code_value(cx: &Ctx, o: &mut Out, number: u64) {
    o.s(&format!(
        "{{ const __DEFINE_ERR_CODE: {DE}::Code = {DE}::__private::code_or_placeholder({}, {number}); __DEFINE_ERR_CODE }}",
        cx.ns
    ));
}

fn category(o: &mut Out, v: &VariantInfo) {
    o.s("::define_err::Category::");
    match &v.meta.category {
        Some(name) => o.tree(TokenTree::Ident(name.clone())),
        None => o.ident("Unknown"),
    };
}

fn severity(o: &mut Out, v: &VariantInfo) {
    match &v.meta.severity {
        Some(TokenTree::Literal(l)) => {
            o.s("::define_err::__private::severity::<")
                .tree(TokenTree::Literal(l.clone()))
                .s(">()");
        }
        Some(name) => {
            o.brace(|o| {
                o.s("#[allow(unused_imports)] use ::define_err::__private::named_levels::*;")
                    .tree(name.clone());
            });
        }
        None => {
            o.s("::define_err::Category::default_severity")
                .paren(|o| category(o, v));
        }
    }
}

fn kinds(o: &mut Out, v: &VariantInfo) {
    match &v.meta.kinds {
        Some(list) => {
            o.brace(|o| {
                o.s("#[allow(unused_imports)] use ::define_err::__private::platform_kinds::*; ::define_err::Kinds::NONE");
                for k in list {
                    o.s(".union").paren(|o| {
                        o.trees(k);
                    });
                }
            });
        }
        None => {
            o.s("::define_err::Kinds::ERROR");
        }
    }
}

fn public(o: &mut Out, v: &VariantInfo) {
    match &v.meta.public {
        Some(l) => {
            o.tree(TokenTree::Literal(l.clone()));
        }
        None => {
            o.s("::define_err::Category::default_public_message")
                .paren(|o| category(o, v));
        }
    }
}

fn action(o: &mut Out, v: &VariantInfo) {
    match &v.meta.action {
        Some(name) => {
            o.s("::define_err::Action::")
                .tree(TokenTree::Ident(name.clone()));
        }
        None => {
            o.s("::define_err::Category::default_action")
                .paren(|o| category(o, v));
        }
    }
}

fn retryable(o: &mut Out, v: &VariantInfo) {
    match v.meta.retryable {
        Some(value) => {
            o.ident(if value { "true" } else { "false" });
        }
        None => {
            o.s("::define_err::Category::is_transient")
                .paren(|o| category(o, v));
        }
    }
}

fn retry_after(o: &mut Out, v: &VariantInfo) {
    if let Some((ms, value)) = &v.meta.retry_after {
        o.s(SOME).paren(|o| {
            o.s(if *ms {
                "::core::time::Duration::from_millis"
            } else {
                "::core::time::Duration::from_secs"
            })
            .paren(|o| {
                o.tree(TokenTree::Literal(value.clone()));
            });
        });
    } else if let Some(f) = field(v, Role::RetryAfter) {
        o.s("::define_err::__private::retry_after_of!").paren(|o| {
            o.tree(binding(f));
        });
    } else {
        o.s(NONE);
    }
}

fn help(o: &mut Out, v: &VariantInfo) {
    match &v.meta.code {
        Some(code) => {
            o.s(SOME).paren(|o| {
                o.tree(TokenTree::Literal(code.help.clone()));
            });
        }
        None => {
            o.s(NONE);
        }
    }
}

/// The variant's catalog entry, a `const` expression.
fn entry(cx: &Ctx, o: &mut Out, v: &VariantInfo) {
    let Some(code) = &v.meta.code else { return };
    o.s("::define_err::CodeInfo::new").paren(|o| {
        o.s(&format!(
            "{DE}::__private::code_or_placeholder({}, {}),",
            cx.ns, code.number
        ));
        match &code.title {
            Some(t) => o.tree(TokenTree::Literal(t.clone())),
            None if cx.m.is_enum => o.s("::core::stringify!").paren(|o| {
                o.tree(TokenTree::Ident(v.name.clone()));
            }),
            None => o.s("::core::stringify!").paren(|o| {
                o.tree(TokenTree::Ident(cx.m.name.clone()));
            }),
        };
        o.punct(',').tree(TokenTree::Literal(code.help.clone()));
    });
    o.s(".with_category").paren(|o| category(o, v));
    o.s(".with_severity").paren(|o| severity(o, v));
    o.s(".with_kinds").paren(|o| kinds(o, v));
    o.s(".with_action").paren(|o| action(o, v));
    // Only a written `#[public]` marks the text as the owner's
    // (`CodeInfo::has_own_public`); `with_category` already set the default.
    if let Some(text) = &v.meta.public {
        o.s(".with_public").paren(|o| {
            o.tree(TokenTree::Literal(text.clone()));
        });
    }
    o.s(".with_type_name").paren(|o| type_name(cx, o, v));
    if let Some(docs) = &cx.m.header.docs {
        o.s(".with_docs").paren(|o| {
            o.tree(TokenTree::Literal(docs.clone()));
        });
    }
    o.s(".with_state").paren(|o| match &code.deprecated {
        None => {
            o.s("::define_err::CodeState::Active");
        }
        Some(since) => {
            o.s("::define_err::CodeState::Deprecated").brace(|o| {
                o.s("since:")
                    .tree(TokenTree::Literal(since.clone()))
                    .s(", replacement:");
                match code.replacement {
                    Some((rep, _)) => {
                        o.s(&format!(
                            "{SOME}({DE}::__private::code_or_placeholder({}, {rep}))",
                            cx.ns
                        ));
                    }
                    None => {
                        o.s(NONE);
                    }
                }
            });
        }
    });
}

// ---------------------------------------------------------------------------
// G5: ErrorInfo

fn info(cx: &Ctx, o: &mut Out) {
    let mut preds = Vec::new();
    if !cx.m.generics.is_empty() {
        let mut p = Out::new();
        p.s("Self: ::core::error::Error");
        preds.push(p.finish());
    }
    let any = |role: Role| cx.m.variants.iter().any(|v| field(v, role).is_some());
    impl_block(cx, o, &path("::define_err::ErrorInfo"), &preds, |o| {
        if cx.plain {
            if any(Role::RetryAfter) {
                method(
                    cx,
                    o,
                    "retry_after",
                    "::core::option::Option<::core::time::Duration>",
                    retry_after,
                );
            }
            if any(Role::Location) {
                location(cx, o);
            }
            o.s("fn type_name(&self) -> &'static str");
            o.brace(|o| {
                o.s("match *self");
                o.brace(|o| {
                    for v in &cx.m.variants {
                        pattern(cx, o, v, false);
                        o.s("=>");
                        type_name(cx, o, v);
                        o.punct(',');
                    }
                });
            });
            return;
        }
        method(
            cx,
            o,
            "code",
            "::core::option::Option<::define_err::Code>",
            |o, v| match &v.meta.code {
                Some(code) => {
                    o.s(SOME).paren(|o| code_value(cx, o, code.number));
                }
                None => {
                    o.s(NONE);
                }
            },
        );
        method(
            cx,
            o,
            "code_info",
            "::core::option::Option<&'static ::define_err::CodeInfo>",
            |o, v| {
                if v.meta.code.is_some() {
                    o.brace(|o| {
                        o.s("const __DEFINE_ERR_ENTRY: ::define_err::CodeInfo =");
                        entry(cx, o, v);
                        o.s("; ::core::option::Option::Some(&__DEFINE_ERR_ENTRY)");
                    });
                } else {
                    o.s(NONE);
                }
            },
        );
        method(cx, o, "category", "::define_err::Category", category);
        method(cx, o, "severity", "::define_err::Severity", severity);
        method(cx, o, "kinds", "::define_err::Kinds", kinds);
        method(cx, o, "public_message", "&'static str", public);
        method(cx, o, "help", "::core::option::Option<&'static str>", help);
        method(cx, o, "action", "::define_err::Action", action);
        method(cx, o, "is_retryable", "bool", retryable);
        method(
            cx,
            o,
            "retry_after",
            "::core::option::Option<::core::time::Duration>",
            retry_after,
        );
        location(cx, o);
        method(cx, o, "type_name", "&'static str", |o, v| {
            type_name(cx, o, v);
        });
    });
}

/// One `ErrorInfo` method: each variant's own value, or for a transparent
/// variant the inner value's, falling back to the own value when the inner
/// value has no `ErrorInfo`.
fn method(
    cx: &Ctx,
    o: &mut Out,
    name: &str,
    ret: &str,
    mut own: impl FnMut(&mut Out, &VariantInfo),
) {
    o.s(&format!("fn {name}(&self) -> {ret}"));
    o.brace(|o| {
        match_self(cx, o, |o, v| match inner(v) {
            Some(f) => {
                o.s("match ::define_err::__private::info_of!").paren(|o| {
                    o.tree(binding(f));
                });
                o.brace(|o| {
                    o.s(&format!("{SOME}(__define_err_info) => {DE}::ErrorInfo::{name}(__define_err_info), {NONE} =>"));
                    own(o, v);
                    o.punct(',');
                });
            }
            None => own(o, v),
        });
    });
}

fn location(cx: &Ctx, o: &mut Out) {
    o.s("fn location(&self) -> ::core::option::Option<::define_err::Location>");
    o.brace(|o| {
        match_self(cx, o, |o, v| {
            let at = field(v, Role::Location);
            match (inner(v), at) {
                (Some(f), at) => {
                    o.brace(|o| {
                        o.s("let __define_err_inner: ::core::option::Option<::define_err::Location> = match ::define_err::__private::info_of!");
                        o.paren(|o| {
                            o.tree(binding(f));
                        });
                        o.s(&format!(
                            "{{ {SOME}(__define_err_info) => {DE}::ErrorInfo::location(__define_err_info), {NONE} => {NONE}, }};"
                        ));
                        o.s("__define_err_inner");
                        if let Some(at) = at {
                            o.s(".or").paren(|o| {
                                o.s(SOME).paren(|o| {
                                    o.punct('*').tree(binding(at));
                                });
                            });
                        }
                    });
                }
                (None, Some(at)) => {
                    o.s(SOME).paren(|o| {
                        o.punct('*').tree(binding(at));
                    });
                }
                (None, None) => {
                    o.s(NONE);
                }
            }
        });
    });
}

// ---------------------------------------------------------------------------
// G4: From

fn from(cx: &Ctx, o: &mut Out, v: &VariantInfo) {
    let Some(src) = v.fields.iter().find(|f| f.from) else {
        return;
    };
    let mut tr = Out::new();
    tr.s("::core::convert::From")
        .punct('<')
        .trees(&src.ty)
        .punct('>');
    impl_block(cx, o, &tr.finish(), &[], |o| {
        o.s("#[track_caller] #[inline] fn from").paren(|o| {
            o.s("__define_err_value:").trees(&src.ty);
        });
        o.s("-> Self");
        o.brace(|o| {
            if cx.m.is_enum {
                o.s("Self::").tree(TokenTree::Ident(v.name.clone()));
            } else {
                o.ident("Self");
            }
            let value = |o: &mut Out, f: &FieldInfo| {
                if f.from {
                    o.ident("__define_err_value");
                } else {
                    o.s("::core::panic::Location::caller()");
                }
            };
            if v.style == Style::Named {
                o.brace(|o| {
                    for f in &v.fields {
                        if let Some(ident) = &f.ident {
                            o.tree(TokenTree::Ident(ident.clone())).punct(':');
                        }
                        value(o, f);
                        o.punct(',');
                    }
                });
            } else {
                o.paren(|o| {
                    for f in &v.fields {
                        value(o, f);
                        o.punct(',');
                    }
                });
            }
        });
    });
}

// ---------------------------------------------------------------------------
// G6, G7: code constants and CATALOG

fn doc(o: &mut Out, text: &str) {
    o.punct('#').bracket(|o| {
        o.s("doc =").str_lit(text);
    });
}

fn inherent(cx: &Ctx, o: &mut Out) {
    let Some((ns_text, _, _)) = &cx.m.header.namespace else {
        return;
    };
    impl_block(cx, o, &TokenStream::new(), &[], |o| {
        for v in &cx.m.variants {
            let Some(code) = &v.meta.code else { continue };
            let Some(name) = &code.name else { continue };
            doc(
                o,
                &format!(
                    "The code number {} in namespace {ns_text}. Generated by `derive(Error)`.",
                    code.number
                ),
            );
            if let Some(since) = &code.deprecated {
                o.punct('#').bracket(|o| {
                    o.s("deprecated").paren(|o| {
                        o.s("since =").tree(TokenTree::Literal(since.clone()));
                        o.s(", note = \"this code is deprecated; its catalog entry names the replacement\"");
                    });
                });
            }
            o.trees(&cx.m.vis)
                .ident("const")
                .tree(TokenTree::Ident(name.clone()))
                .s(": ::define_err::Code =");
            code_value(cx, o, code.number);
            o.punct(';');
        }
        doc(o, "The catalog entries of this type: one per code, plus its retired numbers. Generated by `derive(Error)`.");
        o.trees(&cx.m.vis)
            .s("const CATALOG: &'static [::define_err::CodeInfo] =");
        o.brace(|o| {
            o.s("const PARTS: &[&[::define_err::CodeInfo]] =").punct('&').bracket(|o| {
                for v in &cx.m.variants {
                    o.punct('&').bracket(|o| {
                        if v.meta.code.is_some() {
                            entry(cx, o, v);
                        }
                    });
                    o.punct(',');
                }
                for (n, _) in &cx.m.header.retired {
                    o.s(&format!("&[{DE}::__private::retired_code({}, {n})],", cx.ns));
                }
            });
            o.s("; const LEN: usize = ::define_err::__private::catalog_len(PARTS);");
            o.s("const ALL: [::define_err::CodeInfo; LEN] = ::define_err::__private::catalog::<LEN>(PARTS); &ALL");
        });
        o.punct(';');
    });
}

// ---------------------------------------------------------------------------
// G8: the type's compile-time checks. The macro has already checked each
// rule with a precise span; these keep define-err's own checks in force.

fn checks(cx: &Ctx, o: &mut Out) {
    let Some((ns_text, width, _)) = &cx.m.header.namespace else {
        return;
    };
    let codes: Vec<_> =
        cx.m.variants
            .iter()
            .filter_map(|v| v.meta.code.as_ref())
            .collect();
    let mut body = format!("#[allow(unused_variables)] let namespace = {DE}::__private::namespace(\"{ns_text}\", {width});");
    for c in &codes {
        let _ = write!(
            body,
            "{DE}::__private::check_number(namespace, {});",
            c.number
        );
    }
    let numbers: Vec<String> = codes.iter().map(|c| c.number.to_string()).collect();
    let retired: Vec<String> =
        cx.m.header
            .retired
            .iter()
            .map(|(n, _)| n.to_string())
            .collect();
    let reps: Vec<String> = codes
        .iter()
        .map(|c| match c.replacement {
            Some((r, _)) => format!("&[({}, {r})]", c.number),
            None => "&[]".to_string(),
        })
        .collect();
    let _ = write!(body,
        "{DE}::__private::check_block(\"derive(Error): duplicate code number in namespace {ns_text}\", &[{}], &[{}], &[{}]);",
        numbers.join(", "),
        retired.join(", "),
        reps.join(", ")
    );
    o.s("const _: () =").brace(|o| {
        o.s(&body);
        if let Some(docs) = &cx.m.header.docs {
            o.s("::define_err::__private::check_docs").paren(|o| {
                o.tree(TokenTree::Literal(docs.clone()));
            });
            o.punct(';');
        }
    });
    o.punct(';');
}
