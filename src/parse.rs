//! The derive input, read token by token: attributes, visibility, name,
//! generics, where clause, and the enum or struct body. Types and
//! expressions are never interpreted, only collected and copied.

use proc_macro::{Delimiter, Ident, Spacing, Span, TokenStream, TokenTree};

/// A mistake in the input, reported at `.0`.
pub(crate) type Error = (Span, String);

pub(crate) type Result<T> = core::result::Result<T, Error>;

pub(crate) fn err<T>(span: Span, message: impl Into<String>) -> Result<T> {
    Err((span, message.into()))
}

/// One outer attribute, `#[name args...]`.
pub(crate) struct Attr {
    /// The span of the whole attribute, for errors.
    pub(crate) span: Span,
    /// The first path segment (`error`, `doc`, `cfg`, ...), or empty.
    pub(crate) name: String,
    /// The tokens after the first path segment.
    pub(crate) args: Vec<TokenTree>,
}

pub(crate) struct Item {
    pub(crate) attrs: Vec<Attr>,
    pub(crate) vis: Vec<TokenTree>,
    pub(crate) name: Ident,
    pub(crate) generics: Generics,
    pub(crate) body: Body,
}

pub(crate) enum Body {
    Enum(Vec<Variant>),
    Struct(Variant),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub(crate) enum Style {
    Unit,
    Named,
    Tuple,
}

/// An enum variant, or a struct seen as its one variant.
pub(crate) struct Variant {
    pub(crate) attrs: Vec<Attr>,
    pub(crate) name: Ident,
    pub(crate) style: Style,
    pub(crate) fields: Vec<Field>,
}

pub(crate) struct Field {
    pub(crate) attrs: Vec<Attr>,
    /// The name of a named field; `None` for a tuple field.
    pub(crate) ident: Option<Ident>,
    pub(crate) index: usize,
    pub(crate) ty: Vec<TokenTree>,
}

#[derive(Default)]
pub(crate) struct Generics {
    pub(crate) params: Vec<Param>,
    pub(crate) where_preds: Vec<Vec<TokenTree>>,
}

pub(crate) struct Param {
    /// The parameter as declared, without a default: `'a: 'b`, `T: Clone`,
    /// `const N: usize`.
    pub(crate) decl: Vec<TokenTree>,
    /// The parameter as used: `'a`, `T`, `N`.
    pub(crate) usage: Vec<TokenTree>,
    /// The name of a type parameter, for bound inference.
    pub(crate) type_name: Option<String>,
}

impl Generics {
    pub(crate) fn is_empty(&self) -> bool {
        self.params.is_empty()
    }

    pub(crate) fn has_type_param(&self, ty: &[TokenTree]) -> bool {
        let names: Vec<&str> = self
            .params
            .iter()
            .filter_map(|p| p.type_name.as_deref())
            .collect();
        !names.is_empty() && mentions(ty, &names)
    }
}

fn mentions(tokens: &[TokenTree], names: &[&str]) -> bool {
    tokens.iter().any(|tree| match tree {
        TokenTree::Ident(ident) => names.contains(&ident.to_string().as_str()),
        TokenTree::Group(group) => {
            let inner: Vec<TokenTree> = group.stream().into_iter().collect();
            mentions(&inner, names)
        }
        _ => false,
    })
}

/// A cursor over one level of token trees.
struct Cursor {
    tokens: Vec<TokenTree>,
    pos: usize,
    end: Span,
}

impl Cursor {
    fn new(stream: TokenStream, end: Span) -> Cursor {
        Cursor {
            tokens: stream.into_iter().collect(),
            pos: 0,
            end,
        }
    }

    fn peek(&self) -> Option<&TokenTree> {
        self.tokens.get(self.pos)
    }

    fn next(&mut self) -> Option<TokenTree> {
        let tree = self.tokens.get(self.pos).cloned();
        if tree.is_some() {
            self.pos += 1;
        }
        tree
    }

    fn at_end(&self) -> bool {
        self.pos >= self.tokens.len()
    }

    fn span(&self) -> Span {
        self.peek().map_or(self.end, TokenTree::span)
    }

    fn is_punct(&self, ch: char) -> bool {
        matches!(self.peek(), Some(TokenTree::Punct(p)) if p.as_char() == ch)
    }

    fn is_ident(&self, text: &str) -> bool {
        matches!(self.peek(), Some(TokenTree::Ident(i)) if i.to_string() == text)
    }

    fn ident(&mut self, what: &str) -> Result<Ident> {
        match self.next() {
            Some(TokenTree::Ident(ident)) => Ok(ident),
            Some(other) => err(other.span(), format!("expected {what}")),
            None => err(self.end, format!("expected {what}")),
        }
    }

    fn expect_punct(&mut self, ch: char) -> Result<()> {
        if self.is_punct(ch) {
            self.pos += 1;
            Ok(())
        } else {
            err(self.span(), format!("expected `{ch}`"))
        }
    }

    /// Outer attributes.
    fn attrs(&mut self) -> Result<Vec<Attr>> {
        let mut attrs = Vec::new();
        while self.is_punct('#') {
            let pound = self.span();
            self.pos += 1;
            match self.next() {
                Some(TokenTree::Group(group)) if group.delimiter() == Delimiter::Bracket => {
                    let mut inner = group.stream().into_iter();
                    let name = match inner.next() {
                        Some(TokenTree::Ident(ident)) => ident.to_string(),
                        _ => String::new(),
                    };
                    attrs.push(Attr {
                        span: group.span(),
                        name,
                        args: inner.collect(),
                    });
                }
                _ => return err(pound, "expected an attribute after `#`"),
            }
        }
        Ok(attrs)
    }

    /// `pub`, `pub(crate)`, `pub(super)`, `pub(self)`, `pub(in path)`, or
    /// nothing.
    fn vis(&mut self) -> Vec<TokenTree> {
        let mut vis = Vec::new();
        if self.is_ident("pub") {
            vis.extend(self.next());
            if let Some(TokenTree::Group(group)) = self.peek() {
                let first = group.stream().into_iter().next();
                let restricted = group.delimiter() == Delimiter::Parenthesis
                    && matches!(&first, Some(TokenTree::Ident(i))
                        if matches!(i.to_string().as_str(), "crate" | "self" | "super" | "in"));
                if restricted {
                    vis.extend(self.next());
                }
            }
        }
        vis
    }

    /// Tokens up to a `,` outside angle brackets (the comma is consumed but
    /// not returned), or the end.
    fn until_comma(&mut self) -> Vec<TokenTree> {
        let mut out = Vec::new();
        let mut depth = Depth::default();
        while let Some(tree) = self.peek() {
            if depth.is_zero() && matches!(tree, TokenTree::Punct(p) if p.as_char() == ',') {
                self.pos += 1;
                break;
            }
            depth.step(tree);
            out.extend(self.next());
        }
        out
    }
}

/// Angle-bracket depth over a token sequence. `->` is an arrow, not a
/// closing bracket.
#[derive(Default)]
pub(crate) struct Depth {
    depth: usize,
    after_minus: bool,
}

impl Depth {
    pub(crate) fn is_zero(&self) -> bool {
        self.depth == 0
    }

    pub(crate) fn step(&mut self, tree: &TokenTree) {
        let mut minus = false;
        if let TokenTree::Punct(p) = tree {
            match p.as_char() {
                '<' => self.depth += 1,
                '>' if !self.after_minus => self.depth = self.depth.saturating_sub(1),
                '-' => minus = p.spacing() == Spacing::Joint,
                _ => {}
            }
        }
        self.after_minus = minus;
    }
}

/// Splits tokens at commas outside angle brackets, dropping empty pieces.
pub(crate) fn split_commas(tokens: &[TokenTree]) -> Vec<Vec<TokenTree>> {
    let mut pieces = Vec::new();
    let mut current = Vec::new();
    let mut depth = Depth::default();
    for tree in tokens {
        if depth.is_zero() && matches!(tree, TokenTree::Punct(p) if p.as_char() == ',') {
            if !current.is_empty() {
                pieces.push(core::mem::take(&mut current));
            }
            continue;
        }
        depth.step(tree);
        current.push(tree.clone());
    }
    if !current.is_empty() {
        pieces.push(current);
    }
    pieces
}

pub(crate) fn item(input: TokenStream) -> Result<Item> {
    let mut c = Cursor::new(input, Span::call_site());
    let attrs = c.attrs()?;
    let vis = c.vis();
    let keyword = c.ident("`enum` or `struct`")?;
    let kind = keyword.to_string();
    if kind == "union" {
        return err(
            keyword.span(),
            "derive(Error) does not support unions; use an enum or a struct",
        );
    }
    if kind != "enum" && kind != "struct" {
        return err(keyword.span(), "expected `enum` or `struct`");
    }
    let name = c.ident("a type name")?;
    let mut generics = if c.is_punct('<') {
        generics(&mut c)?
    } else {
        Generics::default()
    };

    let body = if kind == "enum" {
        if c.is_ident("where") {
            generics.where_preds = where_clause(&mut c);
        }
        match c.next() {
            Some(TokenTree::Group(group)) if group.delimiter() == Delimiter::Brace => {
                Body::Enum(variants(group.stream(), group.span_close())?)
            }
            other => {
                return err(
                    other.map_or(c.end, |t| t.span()),
                    "expected the enum's variants in `{ ... }`",
                )
            }
        }
    } else {
        let (style, fields) = match c.peek() {
            Some(TokenTree::Group(group)) if group.delimiter() == Delimiter::Parenthesis => {
                let fields = fields(group.stream(), Style::Tuple, group.span_close())?;
                c.pos += 1;
                if c.is_ident("where") {
                    generics.where_preds = where_clause(&mut c);
                }
                (Style::Tuple, fields)
            }
            _ => {
                if c.is_ident("where") {
                    generics.where_preds = where_clause(&mut c);
                }
                match c.peek() {
                    Some(TokenTree::Group(group)) if group.delimiter() == Delimiter::Brace => {
                        let fields = fields(group.stream(), Style::Named, group.span_close())?;
                        c.pos += 1;
                        (Style::Named, fields)
                    }
                    _ => (Style::Unit, Vec::new()),
                }
            }
        };
        Body::Struct(Variant {
            attrs: Vec::new(),
            name: name.clone(),
            style,
            fields,
        })
    };
    Ok(Item {
        attrs,
        vis,
        name,
        generics,
        body,
    })
}

/// `<...>` after the type name.
fn generics(c: &mut Cursor) -> Result<Generics> {
    let open = c.span();
    c.pos += 1;
    let mut inner = Vec::new();
    let mut depth = 1usize;
    let mut after_minus = false;
    loop {
        let Some(tree) = c.next() else {
            return err(open, "unclosed `<` in the type's generics");
        };
        let mut minus = false;
        if let TokenTree::Punct(p) = &tree {
            match p.as_char() {
                '<' => depth += 1,
                '>' if !after_minus => {
                    depth -= 1;
                    if depth == 0 {
                        break;
                    }
                }
                '-' => minus = p.spacing() == Spacing::Joint,
                _ => {}
            }
        }
        after_minus = minus;
        inner.push(tree);
    }
    let mut params = Vec::new();
    for mut piece in split_commas(&inner) {
        // Attributes on a parameter are dropped from the impls.
        while matches!(piece.first(), Some(TokenTree::Punct(p)) if p.as_char() == '#')
            && piece.len() >= 2
        {
            piece.drain(..2);
        }
        let decl = until_default(&piece);
        let (usage, type_name) = match piece.first() {
            Some(TokenTree::Punct(p)) if p.as_char() == '\'' => {
                (piece.iter().take(2).cloned().collect(), None)
            }
            Some(TokenTree::Ident(i)) if i.to_string() == "const" => {
                (piece.iter().skip(1).take(1).cloned().collect(), None)
            }
            Some(TokenTree::Ident(i)) => (vec![TokenTree::Ident(i.clone())], Some(i.to_string())),
            _ => return err(open, "cannot read this generic parameter"),
        };
        params.push(Param {
            decl,
            usage,
            type_name,
        });
    }
    Ok(Generics {
        params,
        where_preds: Vec::new(),
    })
}

/// A parameter's tokens before its default (`= ...` outside angle brackets).
fn until_default(piece: &[TokenTree]) -> Vec<TokenTree> {
    let mut out = Vec::new();
    let mut depth = Depth::default();
    for tree in piece {
        if depth.is_zero() && matches!(tree, TokenTree::Punct(p) if p.as_char() == '=') {
            break;
        }
        depth.step(tree);
        out.push(tree.clone());
    }
    out
}

/// `where ...` up to the body or `;`.
fn where_clause(c: &mut Cursor) -> Vec<Vec<TokenTree>> {
    c.pos += 1;
    let mut tokens = Vec::new();
    let mut depth = Depth::default();
    while let Some(tree) = c.peek() {
        let body = matches!(tree, TokenTree::Group(g) if g.delimiter() == Delimiter::Brace)
            || matches!(tree, TokenTree::Punct(p) if p.as_char() == ';');
        if depth.is_zero() && body {
            break;
        }
        depth.step(tree);
        tokens.extend(c.next());
    }
    split_commas(&tokens)
}

fn variants(stream: TokenStream, end: Span) -> Result<Vec<Variant>> {
    let mut c = Cursor::new(stream, end);
    let mut out = Vec::new();
    while !c.at_end() {
        let attrs = c.attrs()?;
        if c.at_end() {
            break;
        }
        let vis = c.vis();
        if let Some(first) = vis.first() {
            return err(first.span(), "enum variants cannot have a visibility");
        }
        let name = c.ident("a variant name")?;
        let (style, fields) = match c.peek() {
            Some(TokenTree::Group(group)) if group.delimiter() == Delimiter::Brace => {
                let f = fields(group.stream(), Style::Named, group.span_close())?;
                c.pos += 1;
                (Style::Named, f)
            }
            Some(TokenTree::Group(group)) if group.delimiter() == Delimiter::Parenthesis => {
                let f = fields(group.stream(), Style::Tuple, group.span_close())?;
                c.pos += 1;
                (Style::Tuple, f)
            }
            _ => (Style::Unit, Vec::new()),
        };
        // An explicit discriminant is skipped; the comma ends the variant.
        if c.is_punct('=') {
            c.pos += 1;
        }
        c.until_comma();
        out.push(Variant {
            attrs,
            name,
            style,
            fields,
        });
    }
    Ok(out)
}

fn fields(stream: TokenStream, style: Style, end: Span) -> Result<Vec<Field>> {
    let mut c = Cursor::new(stream, end);
    let mut out = Vec::new();
    while !c.at_end() {
        let attrs = c.attrs()?;
        if c.at_end() {
            break;
        }
        let _vis = c.vis();
        let span = c.span();
        let ident = if style == Style::Named {
            let ident = c.ident("a field name")?;
            c.expect_punct(':')?;
            Some(ident)
        } else {
            None
        };
        let ty = c.until_comma();
        if ty.is_empty() {
            return err(span, "expected a field type");
        }
        let index = out.len();
        out.push(Field {
            attrs,
            ident,
            index,
            ty,
        });
    }
    Ok(out)
}
