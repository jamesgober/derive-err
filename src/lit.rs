//! Literal values read from their source text. `proc_macro::Literal` gives
//! no value on stable Rust, only the text as written.

use proc_macro::Literal;

/// The value of a string literal: `"..."` with every escape, or a raw
/// string `r"..."` / `r#"..."#`. Byte strings, C strings, characters,
/// numbers, and literals with a suffix are not strings and give `None`.
pub(crate) fn string(lit: &Literal) -> Option<String> {
    let text = lit.to_string();
    if let Some(rest) = text.strip_prefix('r') {
        let hashes = rest.bytes().take_while(|&b| b == b'#').count();
        let body = rest.get(hashes..)?.strip_prefix('"')?;
        let close = format!("\"{}", "#".repeat(hashes));
        let value = body.strip_suffix(close.as_str())?;
        return Some(value.replace("\r\n", "\n"));
    }
    let body = text.strip_prefix('"')?.strip_suffix('"')?;
    unescape(body)
}

/// The body of a normal string literal with its escapes resolved.
fn unescape(body: &str) -> Option<String> {
    let mut out = String::with_capacity(body.len());
    let mut chars = body.chars().peekable();
    while let Some(ch) = chars.next() {
        if ch == '\r' && chars.peek() == Some(&'\n') {
            continue;
        }
        if ch != '\\' {
            out.push(ch);
            continue;
        }
        match chars.next()? {
            'n' => out.push('\n'),
            'r' => out.push('\r'),
            't' => out.push('\t'),
            '\\' => out.push('\\'),
            '0' => out.push('\0'),
            '\'' => out.push('\''),
            '"' => out.push('"'),
            'x' => {
                let hi = chars.next()?.to_digit(16)?;
                let lo = chars.next()?.to_digit(16)?;
                let value = hi * 16 + lo;
                if value > 0x7f {
                    return None;
                }
                out.push(char::from_u32(value)?);
            }
            'u' => {
                if chars.next()? != '{' {
                    return None;
                }
                let mut value: u32 = 0;
                let mut digits = 0;
                loop {
                    let c = chars.next()?;
                    if c == '}' {
                        break;
                    }
                    if c == '_' {
                        continue;
                    }
                    value = value.checked_mul(16)?.checked_add(c.to_digit(16)?)?;
                    digits += 1;
                }
                if digits == 0 || digits > 6 {
                    return None;
                }
                out.push(char::from_u32(value)?);
            }
            // A line continuation: the newline and the whitespace after it
            // are not part of the value.
            '\n' | '\r' => {
                while chars.peek().is_some_and(|c| c.is_whitespace()) {
                    chars.next();
                }
            }
            _ => return None,
        }
    }
    Some(out)
}

/// The value of an unsuffixed (or integer-suffixed) decimal integer literal.
pub(crate) fn int(lit: &Literal) -> Option<u64> {
    let text = lit.to_string();
    // Digits and `_` are ASCII, so the count is a byte offset.
    let len = text
        .chars()
        .take_while(|c| c.is_ascii_digit() || *c == '_')
        .count();
    let digits: String = text.get(..len)?.chars().filter(|c| *c != '_').collect();
    let rest = text.get(len..)?;
    let suffix_ok = matches!(
        rest,
        "" | "u8"
            | "u16"
            | "u32"
            | "u64"
            | "u128"
            | "usize"
            | "i8"
            | "i16"
            | "i32"
            | "i64"
            | "i128"
            | "isize"
    );
    if digits.is_empty() || !suffix_ok {
        return None;
    }
    digits.parse().ok()
}

/// `true` or `false`, from an identifier token's text.
pub(crate) fn boolean(text: &str) -> Option<bool> {
    match text {
        "true" => Some(true),
        "false" => Some(false),
        _ => None,
    }
}
