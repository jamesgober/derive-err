//! Building output tokens without `quote`: fixed code is parsed from text
//! (with the call site's span), and the user's tokens are spliced in as they
//! came, so a mistake inside them is reported where the user wrote it.

use std::str::FromStr;

use proc_macro::{Delimiter, Group, Ident, Literal, Punct, Spacing, Span, TokenStream, TokenTree};

/// A token stream under construction.
#[derive(Default)]
pub(crate) struct Out {
    tokens: Vec<TokenTree>,
}

impl Out {
    pub(crate) fn new() -> Out {
        Out::default()
    }

    /// Fixed code. Every snippet in this crate is balanced Rust that parses.
    pub(crate) fn s(&mut self, code: &str) -> &mut Out {
        // A snippet that does not parse is a bug in this crate; it degrades
        // to a compile error rather than a panic.
        match TokenStream::from_str(code) {
            Ok(stream) => self.tokens.extend(stream),
            Err(_) => self.tokens.extend(compile_error(
                Span::call_site(),
                "derive(Error): internal error building code; please report it",
            )),
        }
        self
    }

    /// The user's tokens, spans kept.
    pub(crate) fn ts(&mut self, stream: &TokenStream) -> &mut Out {
        self.tokens.extend(stream.clone());
        self
    }

    pub(crate) fn tree(&mut self, tree: TokenTree) -> &mut Out {
        self.tokens.push(tree);
        self
    }

    pub(crate) fn trees(&mut self, trees: &[TokenTree]) -> &mut Out {
        self.tokens.extend(trees.iter().cloned());
        self
    }

    pub(crate) fn ident(&mut self, name: &str) -> &mut Out {
        self.tokens
            .push(TokenTree::Ident(Ident::new(name, Span::call_site())));
        self
    }

    pub(crate) fn punct(&mut self, ch: char) -> &mut Out {
        self.tokens
            .push(TokenTree::Punct(Punct::new(ch, Spacing::Alone)));
        self
    }

    pub(crate) fn str_lit(&mut self, text: &str) -> &mut Out {
        self.tokens.push(TokenTree::Literal(Literal::string(text)));
        self
    }

    pub(crate) fn group(&mut self, delimiter: Delimiter, body: impl FnOnce(&mut Out)) -> &mut Out {
        let mut inner = Out::new();
        body(&mut inner);
        self.tokens
            .push(TokenTree::Group(Group::new(delimiter, inner.finish())));
        self
    }

    pub(crate) fn brace(&mut self, body: impl FnOnce(&mut Out)) -> &mut Out {
        self.group(Delimiter::Brace, body)
    }

    pub(crate) fn paren(&mut self, body: impl FnOnce(&mut Out)) -> &mut Out {
        self.group(Delimiter::Parenthesis, body)
    }

    pub(crate) fn bracket(&mut self, body: impl FnOnce(&mut Out)) -> &mut Out {
        self.group(Delimiter::Bracket, body)
    }

    pub(crate) fn finish(self) -> TokenStream {
        self.tokens.into_iter().collect()
    }
}

/// `::core::compile_error! { "message" }` with every token at `span`, so the
/// error points at the user's code.
pub(crate) fn compile_error(span: Span, message: &str) -> TokenStream {
    let mut tokens = Vec::new();
    for part in ["core", "compile_error"] {
        let mut first = Punct::new(':', Spacing::Joint);
        first.set_span(span);
        let mut second = Punct::new(':', Spacing::Alone);
        second.set_span(span);
        tokens.push(TokenTree::Punct(first));
        tokens.push(TokenTree::Punct(second));
        tokens.push(TokenTree::Ident(Ident::new(part, span)));
    }
    let mut bang = Punct::new('!', Spacing::Alone);
    bang.set_span(span);
    tokens.push(TokenTree::Punct(bang));
    let mut lit = Literal::string(message);
    lit.set_span(span);
    let mut group = Group::new(Delimiter::Brace, TokenStream::from(TokenTree::Literal(lit)));
    group.set_span(span);
    tokens.push(TokenTree::Group(group));
    tokens.into_iter().collect()
}
