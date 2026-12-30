//! The derive input as one canonical model: what each variant says, what
//! each field is for, and the type's code header. Every attribute is checked
//! here, so the emitter never sees a malformed one.

use proc_macro::{Delimiter, Ident, Literal, Span, TokenTree};

use crate::lit;
use crate::parse::{err, Attr, Body, Error, Generics, Item, Result, Style, Variant};

/// The highest code number (24 bits).
const MAX_NUMBER: u64 = 16_777_215;

pub(crate) struct Model {
    pub(crate) vis: Vec<TokenTree>,
    pub(crate) name: Ident,
    pub(crate) generics: Generics,
    pub(crate) is_enum: bool,
    pub(crate) header: Header,
    pub(crate) variants: Vec<VariantInfo>,
    /// Whether the derive writes `Display`. With no `#[error]` anywhere,
    /// the user writes it, as with thiserror.
    pub(crate) has_display: bool,
}

#[derive(Default)]
pub(crate) struct Header {
    /// The namespace text as written, its width, and the attribute's span.
    pub(crate) namespace: Option<(String, u8, Span)>,
    pub(crate) docs: Option<Literal>,
    pub(crate) retired: Vec<(u64, Span)>,
}

pub(crate) struct VariantInfo {
    pub(crate) name: Ident,
    pub(crate) style: Style,
    pub(crate) fields: Vec<FieldInfo>,
    pub(crate) message: Message,
    pub(crate) meta: Meta,
}

pub(crate) enum Message {
    /// No `#[error]`: the user writes `Display`.
    None,
    /// `#[error("...", args...)]`; `args` starts with the `,` after the
    /// string, or is empty.
    Text {
        lit: Literal,
        value: String,
        args: Vec<TokenTree>,
    },
    /// `#[error(transparent)]`.
    Transparent,
    /// `#[error(fmt = path)]`.
    Fmt(Vec<TokenTree>),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Role {
    Plain,
    Source,
    Location,
    RetryAfter,
}

pub(crate) struct FieldInfo {
    pub(crate) role: Role,
    pub(crate) from: bool,
    /// The name the match arms bind the field to: the field's own name, or
    /// `__define_err_N` for tuple field `N`.
    pub(crate) binding: Ident,
    /// What a format string calls the field: its name without `r#`, or its
    /// index.
    pub(crate) member: String,
    pub(crate) ident: Option<Ident>,
    pub(crate) ty: Vec<TokenTree>,
}

#[derive(Default)]
pub(crate) struct Meta {
    pub(crate) code: Option<CodeAttr>,
    pub(crate) category: Option<Ident>,
    pub(crate) severity: Option<TokenTree>,
    pub(crate) kinds: Option<Vec<Vec<TokenTree>>>,
    pub(crate) public: Option<Literal>,
    pub(crate) action: Option<Ident>,
    pub(crate) retryable: Option<bool>,
    /// `(milliseconds?, value)`.
    pub(crate) retry_after: Option<(bool, Literal)>,
}

impl Meta {
    pub(crate) fn is_empty(&self) -> bool {
        self.code.is_none()
            && self.category.is_none()
            && self.severity.is_none()
            && self.kinds.is_none()
            && self.public.is_none()
            && self.action.is_none()
            && self.retryable.is_none()
            && self.retry_after.is_none()
    }
}

pub(crate) struct CodeAttr {
    pub(crate) span: Span,
    pub(crate) number: u64,
    pub(crate) name: Option<Ident>,
    pub(crate) help: Literal,
    pub(crate) title: Option<Literal>,
    pub(crate) deprecated: Option<Literal>,
    pub(crate) replacement: Option<(u64, Span)>,
}

const META: &[&str] = &[
    "code",
    "category",
    "severity",
    "kinds",
    "public",
    "action",
    "retryable",
    "retry_after",
];
const HEADER: &[&str] = &["namespace", "docs", "retired"];
const FIELD: &[&str] = &["source", "from", "location", "backtrace"];

/// Errors gathered while reading, so one build reports every mistake.
#[derive(Default)]
struct Errors(Vec<Error>);

impl Errors {
    fn add<T>(&mut self, result: Result<T>) -> Option<T> {
        match result {
            Ok(value) => Some(value),
            Err(e) => {
                self.0.push(e);
                None
            }
        }
    }
}

pub(crate) fn model(item: Item) -> core::result::Result<Model, Vec<Error>> {
    let mut errors = Errors::default();
    let Item {
        attrs,
        vis,
        name,
        generics,
        body,
    } = item;
    let is_enum = matches!(body, Body::Enum(_));

    let mut header = Header::default();
    let mut type_attrs = Vec::new();
    for attr in attrs {
        if HEADER.contains(&attr.name.as_str()) {
            errors.add(read_header(&mut header, &attr));
        } else {
            type_attrs.push(attr);
        }
    }

    let mut variants = Vec::new();
    match body {
        Body::Enum(list) => {
            for attr in &type_attrs {
                if META.contains(&attr.name.as_str()) {
                    errors.0.push((
                        attr.span,
                        "metadata attributes go on the enum's variants".into(),
                    ));
                } else if attr.name == "error" {
                    errors.0.push((
                        attr.span,
                        "`#[error(...)]` goes on each variant of an enum, not on the enum".into(),
                    ));
                } else if FIELD.contains(&attr.name.as_str()) {
                    errors
                        .0
                        .push((attr.span, format!("`#[{}]` belongs on a field", attr.name)));
                }
            }
            for variant in list {
                variants.push(read_variant(variant, &mut errors));
            }
        }
        Body::Struct(mut variant) => {
            for attr in &type_attrs {
                if FIELD.contains(&attr.name.as_str()) {
                    errors
                        .0
                        .push((attr.span, format!("`#[{}]` belongs on a field", attr.name)));
                }
            }
            variant.attrs = type_attrs;
            variants.push(read_variant(variant, &mut errors));
        }
    }

    // As thiserror: an enum with no variants has a (trivial) `Display` too.
    let has_display = (is_enum && variants.is_empty())
        || variants.iter().any(|v| !matches!(v.message, Message::None));
    if has_display {
        for v in &variants {
            if matches!(v.message, Message::None) {
                errors.0.push((
                    v.name.span(),
                    "missing #[error(\"...\")] display attribute".into(),
                ));
            }
        }
    }

    check_codes(&header, &variants, &mut errors);
    check_names(&name, &variants, is_enum, &mut errors);

    if errors.0.is_empty() {
        Ok(Model {
            vis,
            name,
            generics,
            is_enum,
            header,
            variants,
            has_display,
        })
    } else {
        Err(errors.0)
    }
}

fn read_variant(variant: Variant, errors: &mut Errors) -> VariantInfo {
    let Variant {
        attrs,
        name,
        style,
        fields,
    } = variant;
    let mut message = Message::None;
    let mut seen_error = false;
    let mut meta = Meta::default();
    for attr in &attrs {
        match attr.name.as_str() {
            "error" => {
                if seen_error {
                    errors.0.push((
                        attr.span,
                        "only one #[error(...)] attribute is allowed".into(),
                    ));
                } else if let Some(m) = errors.add(read_error(attr)) {
                    message = m;
                }
                seen_error = true;
            }
            n if META.contains(&n) => {
                errors.add(read_meta(&mut meta, attr));
            }
            n if HEADER.contains(&n) => {
                errors.0.push((
                    attr.span,
                    format!("`#[{n}]` goes on the type, not on a variant"),
                ));
            }
            n if FIELD.contains(&n) => {
                errors
                    .0
                    .push((attr.span, format!("`#[{n}]` belongs on a field")));
            }
            _ => {}
        }
    }

    let mut infos = Vec::new();
    let mut source_attr = false;
    for field in fields {
        let mut role = Role::Plain;
        let mut from = false;
        let mut saw_source = false;
        for attr in &field.attrs {
            let next = match attr.name.as_str() {
                "source" | "from" => {
                    if !attr.args.is_empty() {
                        errors
                            .0
                            .push((attr.span, format!("`#[{}]` takes no arguments", attr.name)));
                    }
                    if attr.name == "from" {
                        if from {
                            errors
                                .0
                                .push((attr.span, "duplicate #[from] attribute".into()));
                        }
                        from = true;
                    } else {
                        if saw_source {
                            errors
                                .0
                                .push((attr.span, "duplicate #[source] attribute".into()));
                        }
                        saw_source = true;
                        source_attr = true;
                    }
                    Role::Source
                }
                "location" => Role::Location,
                "retry_after" => {
                    if !attr.args.is_empty() {
                        errors.0.push((
                            attr.span,
                            "on a field, write `#[retry_after]` alone; `#[retry_after(secs = n)]` goes on the variant"
                                .into(),
                        ));
                    }
                    Role::RetryAfter
                }
                "backtrace" => {
                    errors.0.push((
                        attr.span,
                        "`#[backtrace]` is not supported: `Error::provide` is not stable Rust; capture traces with a reporter instead"
                            .into(),
                    ));
                    continue;
                }
                "error" => {
                    errors.0.push((
                        attr.span,
                        "not expected here; the #[error(...)] attribute belongs on top of a struct or an enum variant"
                            .into(),
                    ));
                    continue;
                }
                n if META.contains(&n) || HEADER.contains(&n) => {
                    errors
                        .0
                        .push((attr.span, format!("`#[{n}]` does not go on a field")));
                    continue;
                }
                _ => continue,
            };
            if role != Role::Plain && role != next {
                errors.0.push((
                    attr.span,
                    "a field takes one of `#[source]` or `#[from]`, `#[location]`, `#[retry_after]`".into(),
                ));
            }
            role = next;
        }
        let (binding, member) = match &field.ident {
            Some(ident) => {
                let text = ident.to_string();
                let member = text.strip_prefix("r#").unwrap_or(&text).to_string();
                (ident.clone(), member)
            }
            None => (
                Ident::new(&format!("__define_err_{}", field.index), Span::call_site()),
                field.index.to_string(),
            ),
        };
        infos.push(FieldInfo {
            role,
            from,
            binding,
            member,
            ident: field.ident,
            ty: field.ty,
        });
    }

    // A field named `source` is the source when no field says so.
    if !infos.iter().any(|f| f.role == Role::Source) {
        if let Some(f) = infos
            .iter_mut()
            .find(|f| f.member == "source" && f.role == Role::Plain)
        {
            f.role = Role::Source;
        }
    }

    let span = name.span();
    let count = |role: Role| infos.iter().filter(|f| f.role == role).count();
    if count(Role::Source) > 1 {
        errors.0.push((
            span,
            "a variant has more than one source field (`#[source]` or `#[from]`)".into(),
        ));
    }
    if count(Role::Location) > 1 {
        errors.0.push((
            span,
            "a variant has more than one `#[location]` field".into(),
        ));
    }
    if count(Role::RetryAfter) > 1 {
        errors.0.push((
            span,
            "a variant has more than one `#[retry_after]` field".into(),
        ));
    }
    if count(Role::RetryAfter) > 0 && meta.retry_after.is_some() {
        errors.0.push((
            span,
            "a variant has both `#[retry_after(...)]` and a `#[retry_after]` field; keep one"
                .into(),
        ));
    }
    if infos.iter().any(|f| f.from) && infos.iter().any(|f| !f.from && f.role != Role::Location) {
        errors.0.push((
            span,
            "#[from] needs a variant whose only other field is an optional #[location]".into(),
        ));
    }
    if matches!(message, Message::Transparent) {
        let inner: Vec<&FieldInfo> = infos.iter().filter(|f| f.role != Role::Location).collect();
        if inner.len() != 1 {
            errors.0.push((
                span,
                "#[error(transparent)] requires exactly one field".into(),
            ));
        } else if source_attr {
            errors
                .0
                .push((span, "transparent variant can't contain #[source]".into()));
        }
    }

    VariantInfo {
        name,
        style,
        fields: infos,
        message,
        meta,
    }
}

/// The tokens inside `name(...)`, or `None` for a bare `#[name]`.
fn paren(attr: &Attr) -> Result<Option<Vec<TokenTree>>> {
    match attr.args.as_slice() {
        [] => Ok(None),
        [TokenTree::Group(g)] if g.delimiter() == Delimiter::Parenthesis => {
            Ok(Some(g.stream().into_iter().collect()))
        }
        _ => err(attr.span, format!("expected `#[{}(...)]`", attr.name)),
    }
}

fn read_error(attr: &Attr) -> Result<Message> {
    let usage = "expected `#[error(\"...\")]`, `#[error(transparent)]`, or `#[error(fmt = path)]`";
    let Some(inner) = paren(attr)? else {
        return err(attr.span, usage);
    };
    match inner.as_slice() {
        [TokenTree::Literal(l), rest @ ..] => {
            let Some(value) = lit::string(l) else {
                return err(l.span(), "the message must be a string literal");
            };
            if let Some(first) = rest.first() {
                if !matches!(first, TokenTree::Punct(p) if p.as_char() == ',') {
                    return err(first.span(), "expected `,` after the message");
                }
            }
            Ok(Message::Text {
                lit: l.clone(),
                value,
                args: rest.to_vec(),
            })
        }
        [TokenTree::Ident(i)] if i.to_string() == "transparent" => Ok(Message::Transparent),
        [TokenTree::Ident(i), TokenTree::Punct(p), path @ ..]
            if i.to_string() == "fmt" && p.as_char() == '=' =>
        {
            if path.is_empty() {
                return err(attr.span, "expected a path after `fmt =`");
            }
            Ok(Message::Fmt(path.to_vec()))
        }
        _ => err(attr.span, usage),
    }
}

fn single_ident(attr: &Attr, example: &str) -> Result<Ident> {
    match paren(attr)?.as_deref() {
        Some([TokenTree::Ident(i)]) => Ok(i.clone()),
        _ => err(
            attr.span,
            format!("`#[{}]` takes one name, for example `{example}`", attr.name),
        ),
    }
}

fn string_arg(attr: &Attr, example: &str) -> Result<(Literal, String)> {
    if let Some([TokenTree::Literal(l)]) = paren(attr)?.as_deref() {
        if let Some(value) = lit::string(l) {
            return Ok((l.clone(), value));
        }
    }
    err(
        attr.span,
        format!(
            "`#[{}]` takes one string, for example `{example}`",
            attr.name
        ),
    )
}

fn read_meta(meta: &mut Meta, attr: &Attr) -> Result<()> {
    let duplicate = match attr.name.as_str() {
        "code" => meta.code.is_some(),
        "category" => meta.category.is_some(),
        "severity" => meta.severity.is_some(),
        "kinds" => meta.kinds.is_some(),
        "public" => meta.public.is_some(),
        "action" => meta.action.is_some(),
        "retryable" => meta.retryable.is_some(),
        _ => meta.retry_after.is_some(),
    };
    if duplicate {
        return err(
            attr.span,
            format!("`#[{}]` is written twice on one variant", attr.name),
        );
    }
    match attr.name.as_str() {
        "code" => meta.code = Some(read_code(attr)?),
        "category" => meta.category = Some(single_ident(attr, "#[category(Unavailable)]")?),
        "action" => meta.action = Some(single_ident(attr, "#[action(FixConfig)]")?),
        "severity" => {
            let usage = "`#[severity]` takes a name (`CRITICAL`) or a number from 1 to 24";
            meta.severity = Some(match paren(attr)?.as_deref() {
                Some([TokenTree::Ident(i)]) => TokenTree::Ident(i.clone()),
                Some([TokenTree::Literal(l)]) => match lit::int(l) {
                    Some(1..=24) => TokenTree::Literal(l.clone()),
                    _ => return err(l.span(), usage),
                },
                _ => return err(attr.span, usage),
            });
        }
        "kinds" => {
            let usage =
                "`#[kinds]` takes kinds joined by `|`, for example `#[kinds(ERROR | SECURITY)]`";
            let Some(inner) = paren(attr)? else {
                return err(attr.span, usage);
            };
            let mut kinds = vec![Vec::new()];
            for tree in inner {
                match &tree {
                    TokenTree::Punct(p) if p.as_char() == '|' => kinds.push(Vec::new()),
                    TokenTree::Ident(_) => kinds
                        .last_mut()
                        .into_iter()
                        .for_each(|k| k.push(tree.clone())),
                    TokenTree::Punct(p) if p.as_char() == ':' => {
                        kinds
                            .last_mut()
                            .into_iter()
                            .for_each(|k| k.push(tree.clone()));
                    }
                    _ => return err(tree.span(), usage),
                }
            }
            if kinds.iter().any(Vec::is_empty) {
                return err(attr.span, usage);
            }
            meta.kinds = Some(kinds);
        }
        "public" => {
            let (l, value) = string_arg(attr, "#[public(\"The service is busy.\")]")?;
            if value.len() > 512 {
                return err(l.span(), "a public message is longer than 512 bytes");
            }
            meta.public = Some(l);
        }
        "retryable" => {
            meta.retryable = Some(match paren(attr)?.as_deref() {
                None => true,
                Some([TokenTree::Ident(i)]) if lit::boolean(&i.to_string()).is_some() => {
                    lit::boolean(&i.to_string()).unwrap_or(true)
                }
                _ => {
                    return err(
                        attr.span,
                        "write `#[retryable]`, `#[retryable(true)]`, or `#[retryable(false)]`",
                    )
                }
            });
        }
        _ => {
            let usage = "write `#[retry_after(secs = 2)]` or `#[retry_after(ms = 500)]`";
            match paren(attr)?.as_deref() {
                Some([TokenTree::Ident(unit), TokenTree::Punct(eq), TokenTree::Literal(l)])
                    if eq.as_char() == '=' && lit::int(l).is_some() =>
                {
                    let ms = match unit.to_string().as_str() {
                        "secs" => false,
                        "ms" => true,
                        _ => return err(unit.span(), usage),
                    };
                    meta.retry_after = Some((ms, l.clone()));
                }
                _ => return err(attr.span, usage),
            }
        }
    }
    Ok(())
}

fn read_code(attr: &Attr) -> Result<CodeAttr> {
    let order = "write `#[code(n, name = NAME, help = \"...\", title = \"...\", deprecated = \"since\", replacement = n)]` in this order; only the number and `help` are required";
    let Some(inner) = paren(attr)? else {
        return err(attr.span, order);
    };
    let mut pieces = crate::parse::split_commas(&inner).into_iter();
    let number = match pieces.next().as_deref() {
        Some([TokenTree::Literal(l)]) => match lit::int(l) {
            Some(n) if n <= MAX_NUMBER => n,
            Some(_) => return err(l.span(), "a code number must be from 0 to 16777215"),
            None => return err(l.span(), "a code number must be an integer literal from 0 to 16777215"),
        },
        _ => {
            return err(
                attr.span,
                "a code number must be an integer literal from 0 to 16777215, for example `#[code(42, help = \"...\")]`",
            )
        }
    };
    let mut code = CodeAttr {
        span: attr.span,
        number,
        name: None,
        help: Literal::string(""),
        title: None,
        deprecated: None,
        replacement: None,
    };
    let keys = ["name", "help", "title", "deprecated", "replacement"];
    let mut last = None;
    let mut has_help = false;
    for piece in pieces {
        let [TokenTree::Ident(key), TokenTree::Punct(eq), value] = piece.as_slice() else {
            return err(attr.span, order);
        };
        let key_text = key.to_string();
        let Some(pos) = keys.iter().position(|k| *k == key_text) else {
            return err(key.span(), order);
        };
        if eq.as_char() != '=' || last.is_some_and(|l| pos <= l) {
            return err(key.span(), order);
        }
        last = Some(pos);
        match (key_text.as_str(), value) {
            ("name", TokenTree::Ident(i)) => code.name = Some(i.clone()),
            ("replacement", TokenTree::Literal(l)) => match lit::int(l) {
                Some(n) if n <= MAX_NUMBER => code.replacement = Some((n, l.span())),
                _ => {
                    return err(
                        l.span(),
                        "a replacement must be a code number from 0 to 16777215",
                    )
                }
            },
            (_, TokenTree::Literal(l)) if lit::string(l).is_some() => match key_text.as_str() {
                "help" => {
                    code.help = l.clone();
                    has_help = true;
                }
                "title" => code.title = Some(l.clone()),
                "deprecated" => code.deprecated = Some(l.clone()),
                _ => return err(key.span(), order),
            },
            _ => return err(value.span(), order),
        }
    }
    if !has_help {
        return err(
            attr.span,
            "`#[code]` needs `help = \"...\"`: every code ships with its explanation",
        );
    }
    if code.replacement.is_some() && code.deprecated.is_none() {
        return err(attr.span, "`replacement` follows `deprecated = \"since\"`");
    }
    Ok(code)
}

fn read_header(header: &mut Header, attr: &Attr) -> Result<()> {
    match attr.name.as_str() {
        "namespace" => {
            if header.namespace.is_some() {
                return err(attr.span, "`#[namespace]` is written twice");
            }
            let usage = "write `#[namespace(\"DB\")]` or `#[namespace(\"DB\", width = 5)]`";
            let Some(inner) = paren(attr)? else {
                return err(attr.span, usage);
            };
            let pieces = crate::parse::split_commas(&inner);
            let (text, span) = match pieces.first().map(Vec::as_slice) {
                Some([TokenTree::Literal(l)]) => match lit::string(l) {
                    Some(t) => (t, l.span()),
                    None => return err(attr.span, usage),
                },
                _ => return err(attr.span, usage),
            };
            let valid = (1..=6).contains(&text.len())
                && text.bytes().all(|b| b.is_ascii_alphanumeric())
                && text.bytes().next().is_some_and(|b| b.is_ascii_alphabetic());
            if !valid {
                return err(
                    span,
                    "a namespace must be 1 to 6 letters or digits, starting with a letter, for example \"DB\"",
                );
            }
            let width = match pieces.get(1).map(Vec::as_slice) {
                None => 4,
                Some([TokenTree::Ident(k), TokenTree::Punct(eq), TokenTree::Literal(l)])
                    if k.to_string() == "width" && eq.as_char() == '=' =>
                {
                    match lit::int(l) {
                        Some(w @ 1..=8) => u8::try_from(w).unwrap_or(4),
                        _ => return err(l.span(), "width must be from 1 to 8 digits"),
                    }
                }
                Some(_) => return err(attr.span, usage),
            };
            if pieces.len() > 2 {
                return err(attr.span, usage);
            }
            header.namespace = Some((text, width, attr.span));
        }
        "docs" => {
            if header.docs.is_some() {
                return err(attr.span, "`#[docs]` is written twice");
            }
            let (l, value) =
                string_arg(attr, "#[docs(\"https://docs.example.com/errors/{code}\")]")?;
            if !["{code}", "{namespace}", "{number}"]
                .iter()
                .any(|p| value.contains(p))
            {
                return err(
                    l.span(),
                    "the docs template needs {code}, {namespace}, or {number}",
                );
            }
            header.docs = Some(l);
        }
        _ => {
            if !header.retired.is_empty() {
                return err(attr.span, "`#[retired]` is written twice");
            }
            let usage = "write the retired numbers as `#[retired(9, 12)]`";
            let Some(inner) = paren(attr)? else {
                return err(attr.span, usage);
            };
            for piece in crate::parse::split_commas(&inner) {
                match piece.as_slice() {
                    [TokenTree::Literal(l)] => match lit::int(l) {
                        Some(n) if n <= MAX_NUMBER => header.retired.push((n, l.span())),
                        _ => return err(l.span(), "a code number must be from 0 to 16777215"),
                    },
                    _ => return err(attr.span, usage),
                }
            }
        }
    }
    Ok(())
}

/// Codes need a namespace; numbers are unique within the type, retired ones
/// included; a replacement names another code of the type.
fn check_codes(header: &Header, variants: &[VariantInfo], errors: &mut Errors) {
    let codes: Vec<&CodeAttr> = variants
        .iter()
        .filter_map(|v| v.meta.code.as_ref())
        .collect();
    if header.namespace.is_none() {
        for code in &codes {
            errors.0.push((
                code.span,
                "`#[code]` needs `#[namespace(\"...\")]` on the type".into(),
            ));
        }
        return;
    }
    let ns = header.namespace.as_ref().map_or("", |n| n.0.as_str());
    let mut seen: Vec<u64> = Vec::new();
    let numbers = codes
        .iter()
        .map(|c| (c.number, c.span))
        .chain(header.retired.iter().copied());
    for (number, span) in numbers {
        if seen.contains(&number) {
            errors.0.push((
                span,
                format!("duplicate code number {number} in namespace {ns}"),
            ));
        }
        seen.push(number);
    }
    for code in &codes {
        if let Some((rep, span)) = code.replacement {
            if rep == code.number || !codes.iter().any(|c| c.number == rep) {
                errors.0.push((
                    span,
                    "replacement must be another code defined on this type".into(),
                ));
            }
        }
    }
}

/// The probe holds `Type::Variant` in at most 128 ASCII bytes.
fn check_names(name: &Ident, variants: &[VariantInfo], is_enum: bool, errors: &mut Errors) {
    let ty = name.to_string();
    let mut names = Vec::new();
    if is_enum {
        for v in variants {
            names.push((format!("{ty}::{}", v.name), v.name.span()));
        }
    } else {
        names.push((ty, name.span()));
    }
    for (text, span) in names {
        if !text.is_ascii() {
            errors
                .0
                .push((span, "a type or variant name must be ASCII".into()));
        } else if text.len() > 128 {
            errors.0.push((
                span,
                "a type or variant name is longer than 128 bytes".into(),
            ));
        }
    }
}
