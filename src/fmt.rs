//! Messages: the format string's placeholders that name fields become named
//! arguments, `{0}` included, and `.field` or `.0` in the extra arguments
//! become the field's binding. The rules are thiserror's, so a message reads
//! the same under either crate.

use proc_macro::{Delimiter, Group, Ident, Literal, Punct, Spacing, Span, TokenStream, TokenTree};

use crate::model::FieldInfo;
use crate::parse::{err, Result};

/// The formatting trait a placeholder uses, for bound inference.
#[derive(Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub(crate) enum Trait {
    Display,
    Debug,
    Octal,
    LowerHex,
    UpperHex,
    Pointer,
    Binary,
    LowerExp,
    UpperExp,
}

impl Trait {
    pub(crate) fn path(self) -> &'static str {
        match self {
            Trait::Display => "::core::fmt::Display",
            Trait::Debug => "::core::fmt::Debug",
            Trait::Octal => "::core::fmt::Octal",
            Trait::LowerHex => "::core::fmt::LowerHex",
            Trait::UpperHex => "::core::fmt::UpperHex",
            Trait::Pointer => "::core::fmt::Pointer",
            Trait::Binary => "::core::fmt::Binary",
            Trait::LowerExp => "::core::fmt::LowerExp",
            Trait::UpperExp => "::core::fmt::UpperExp",
        }
    }
}

/// How a named argument's value is written.
pub(crate) enum Value {
    /// `{field}`: shown as `Display`, a `Path` through `display()`.
    Shown(usize),
    /// `{field:...}`: the field's reference.
    Plain(usize),
    /// `{field:p}`: the field's own pointer value.
    Pointer(usize),
}

pub(crate) struct Message {
    pub(crate) lit: Literal,
    /// The user's arguments after the string, rewritten, without a trailing
    /// comma; empty or starting with `,`.
    pub(crate) args: Vec<TokenTree>,
    pub(crate) named: Vec<(String, Value)>,
    /// `(field index, trait)` for each field the message formats.
    pub(crate) bounds: Vec<(usize, Trait)>,
}

pub(crate) fn expand(
    lit: &Literal,
    value: &str,
    args: &[TokenTree],
    fields: &[FieldInfo],
    container: &str,
) -> Result<Message> {
    let span = lit.span();
    let (user_named, first_unnamed) = named_args(args);
    let positional_ok = fields.iter().all(|f| f.ident.is_some());

    let mut out = String::with_capacity(value.len() + 16);
    let mut named: Vec<(String, Value)> = Vec::new();
    let mut bounds = Vec::new();
    let mut read = value;
    while let Some(brace) = read.find('{') {
        out.push_str(&read[..=brace]);
        read = &read[brace + 1..];
        if let Some(rest) = read.strip_prefix('{') {
            out.push('{');
            read = rest;
            continue;
        }
        let Some(next) = read.chars().next() else {
            break;
        };
        let member: String = if next.is_ascii_digit() {
            let int = take_while(&mut read, |c| c.is_ascii_digit());
            if !positional_ok {
                if let Some(at) = first_unnamed {
                    return err(
                        at,
                        format!(
                            "ambiguous reference to positional arguments by number in a {container}; change this to a named argument"
                        ),
                    );
                }
            }
            int.to_string()
        } else if next == '_' || next.is_alphabetic() {
            if read.starts_with("r#") {
                continue;
            }
            let ident = take_while(&mut read, |c| c == '_' || c.is_alphanumeric());
            if ident == "_" || user_named.iter().any(|n| n == ident) {
                out.push_str(ident);
                continue;
            }
            ident.to_string()
        } else {
            continue;
        };

        // `}` may be a fill character when it starts the spec and an
        // alignment follows (`{0:}<12?}`).
        let skip = if read.starts_with(":}") && read[2..].starts_with(['<', '^', '>']) {
            3
        } else {
            0
        };
        let Some(end) = read[skip..].find('}').map(|e| e + skip) else {
            out.push_str(&member);
            break;
        };
        let spec = read[..end].trim();
        if !spec.is_empty() && !spec.starts_with(':') {
            out.push_str(&member);
            continue;
        }
        let (bound, shown) = match spec.chars().next_back() {
            Some('?') => (Trait::Debug, false),
            Some('o') => (Trait::Octal, false),
            Some('x') => (Trait::LowerHex, false),
            Some('X') => (Trait::UpperHex, false),
            Some('p') => (Trait::Pointer, false),
            Some('b') => (Trait::Binary, false),
            Some('e') => (Trait::LowerExp, false),
            Some('E') => (Trait::UpperExp, false),
            Some(_) => (Trait::Display, false),
            None => (Trait::Display, true),
        };
        let Some(index) = fields.iter().position(|f| f.member == member) else {
            out.push_str(&member);
            continue;
        };
        if !bounds.contains(&(index, bound)) {
            bounds.push((index, bound));
        }
        let prefix = if shown {
            "__define_err_display_"
        } else if bound == Trait::Pointer {
            "__define_err_pointer_"
        } else {
            "__define_err_field_"
        };
        let mut var = format!("{prefix}{member}");
        while user_named.contains(&var) {
            var.insert(0, '_');
        }
        out.push_str(&var);
        if !named.iter().any(|(n, _)| *n == var) {
            let value = if shown {
                Value::Shown(index)
            } else if bound == Trait::Pointer {
                Value::Pointer(index)
            } else {
                Value::Plain(index)
            };
            named.push((var, value));
        }
    }
    out.push_str(read);

    let mut new_lit = Literal::string(&out);
    new_lit.set_span(span);
    let mut rewritten = shorthand(args, false, fields);
    if matches!(rewritten.last(), Some(TokenTree::Punct(p)) if p.as_char() == ',') {
        rewritten.pop();
    }
    Ok(Message {
        lit: new_lit,
        args: rewritten,
        named,
        bounds,
    })
}

fn take_while<'a>(read: &mut &'a str, keep: impl Fn(char) -> bool) -> &'a str {
    let len = read.find(|c: char| !keep(c)).unwrap_or(read.len());
    let (taken, rest) = read.split_at(len);
    *read = rest;
    taken
}

/// The names of the user's named arguments (`, name = value`), and where
/// the first positional argument starts.
fn named_args(args: &[TokenTree]) -> (Vec<String>, Option<Span>) {
    let mut names = Vec::new();
    let mut first_unnamed = None;
    let mut i = 0;
    while i < args.len() {
        let comma = matches!(&args[i], TokenTree::Punct(p) if p.as_char() == ',');
        if comma {
            let is_named = match (args.get(i + 1), args.get(i + 2), args.get(i + 3)) {
                (Some(TokenTree::Ident(_)), Some(TokenTree::Punct(eq)), next)
                    if eq.as_char() == '=' =>
                {
                    eq.spacing() == Spacing::Alone
                        || !matches!(next, Some(TokenTree::Punct(p)) if matches!(p.as_char(), '=' | '>'))
                }
                _ => false,
            };
            if is_named {
                if let Some(TokenTree::Ident(name)) = args.get(i + 1) {
                    let text = name.to_string();
                    names.push(text.strip_prefix("r#").unwrap_or(&text).to_string());
                }
            } else if first_unnamed.is_none() {
                if let Some(tree) = args.get(i + 1) {
                    first_unnamed = Some(tree.span());
                }
            }
        }
        i += 1;
    }
    (names, first_unnamed)
}

/// `.field` and `.0` at the start of an expression become the field's
/// binding (thiserror's rule).
fn shorthand(tokens: &[TokenTree], mut begin: bool, fields: &[FieldInfo]) -> Vec<TokenTree> {
    let mut out: Vec<TokenTree> = Vec::with_capacity(tokens.len());
    let mut turbofish = 0usize;
    let mut i = 0;
    while i < tokens.len() {
        let tree = &tokens[i];
        if let TokenTree::Group(g) = tree {
            if g.delimiter() == Delimiter::None {
                out.push(tree.clone());
            } else {
                let inner: Vec<TokenTree> = g.stream().into_iter().collect();
                let rewritten: TokenStream = shorthand(&inner, true, fields).into_iter().collect();
                let mut group = Group::new(g.delimiter(), rewritten);
                group.set_span(g.span());
                out.push(TokenTree::Group(group));
            }
            begin = false;
            i += 1;
            continue;
        }

        let dot = matches!(tree, TokenTree::Punct(p) if p.as_char() == '.');
        if begin && dot {
            match tokens.get(i + 1) {
                Some(TokenTree::Ident(_)) => {
                    // `.name`: the binding has the field's own name.
                    begin = false;
                    i += 1;
                    continue;
                }
                Some(TokenTree::Literal(l)) => {
                    let text = l.to_string();
                    let parts: Vec<&str> = text.split('.').collect();
                    let all_digits =
                        |s: &str| !s.is_empty() && s.bytes().all(|b| b.is_ascii_digit());
                    if parts.len() == 1 && all_digits(parts[0]) {
                        out.push(binding_for(parts[0], l.span(), fields));
                        begin = false;
                        i += 2;
                        continue;
                    }
                    if parts.len() == 2 && all_digits(parts[0]) && all_digits(parts[1]) {
                        out.push(binding_for(parts[0], l.span(), fields));
                        let mut p = Punct::new('.', Spacing::Alone);
                        p.set_span(l.span());
                        out.push(TokenTree::Punct(p));
                        let mut second = Literal::u32_unsuffixed(parts[1].parse().unwrap_or(0));
                        second.set_span(l.span());
                        out.push(TokenTree::Literal(second));
                        begin = false;
                        i += 2;
                        continue;
                    }
                }
                _ => {}
            }
        }

        // `..` (not `..=` or `...`) starts an expression.
        if dot && matches!(&tokens.get(i + 1), Some(TokenTree::Punct(p)) if p.as_char() == '.') {
            let third = matches!(&tokens.get(i + 2), Some(TokenTree::Punct(p)) if matches!(p.as_char(), '.' | '='));
            if !third {
                out.push(tree.clone());
                out.push(tokens[i + 1].clone());
                begin = true;
                i += 2;
                continue;
            }
        }

        let mut closes_turbofish = false;
        if let TokenTree::Punct(p) = tree {
            if p.as_char() == '<' {
                let after_path_sep = out.len() >= 2
                    && matches!(&out[out.len() - 1], TokenTree::Punct(a) if a.as_char() == ':')
                    && matches!(&out[out.len() - 2], TokenTree::Punct(b) if b.as_char() == ':');
                if turbofish > 0 || after_path_sep {
                    turbofish += 1;
                }
            } else if p.as_char() == '>' && turbofish > 0 {
                let after_minus =
                    matches!(out.last(), Some(TokenTree::Punct(m)) if m.as_char() == '-');
                if !after_minus {
                    turbofish -= 1;
                    closes_turbofish = true;
                }
            }
        }
        begin = match tree {
            TokenTree::Ident(i) => matches!(
                i.to_string().as_str(),
                "break" | "continue" | "if" | "in" | "match" | "mut" | "return" | "while"
            ),
            TokenTree::Punct(p) => match p.as_char() {
                '+' | '&' | '!' | '^' | ',' | '/' | '=' | '<' | '|' | '%' | ';' | ':' | '*'
                | '-' => true,
                '>' => !closes_turbofish,
                _ => false,
            },
            _ => false,
        };
        out.push(tree.clone());
        i += 1;
    }
    out
}

/// The binding of tuple field `index`, at `span`.
fn binding_for(index: &str, span: Span, fields: &[FieldInfo]) -> TokenTree {
    let name = fields.iter().find(|f| f.member == index).map_or_else(
        || format!("__define_err_{index}"),
        |f| f.binding.to_string(),
    );
    TokenTree::Ident(Ident::new(&name, span))
}
