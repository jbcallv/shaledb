use shale_types::{Result, ShaleError};

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Token {
    pub kind: TokenKind,
    pub pos: usize,
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TokenKind {
    Ident(String),
    QuotedIdent(String),
    Str(String),
    Number(String),
    Symbol(char),
    Op(String),
}

pub fn tokenize(input: &str) -> Result<Vec<Token>> {
    let bytes = input.as_bytes();
    let mut tokens = Vec::new();
    let mut i = 0;

    while i < bytes.len() {
        let ch = bytes[i] as char;
        if ch.is_ascii_whitespace() {
            i += 1;
            continue;
        }
        if ch == '-' && i + 1 < bytes.len() && bytes[i + 1] == b'-' {
            while i < bytes.len() && bytes[i] != b'\n' {
                i += 1;
            }
            continue;
        }
        if ch == '"' || ch == '\'' {
            let (s, next) = read_string(input, i, ch)?;
            let kind = if ch == '"' { TokenKind::QuotedIdent(s) } else { TokenKind::Str(s) };
            tokens.push(Token { kind, pos: i });
            i = next;
            continue;
        }
        if ch.is_ascii_digit() {
            let start = i;
            while i < bytes.len() && ((bytes[i] as char).is_ascii_digit() || bytes[i] == b'.') {
                i += 1;
            }
            tokens.push(Token { kind: TokenKind::Number(input[start..i].to_string()), pos: start });
            continue;
        }
        if ch.is_ascii_alphabetic() || ch == '_' {
            let start = i;
            while i < bytes.len() && ((bytes[i] as char).is_ascii_alphanumeric() || bytes[i] == b'_') {
                i += 1;
            }
            tokens.push(Token { kind: TokenKind::Ident(input[start..i].to_string()), pos: start });
            continue;
        }
        if let Some((op, len)) = match_two_char_op(&input[i..]) {
            tokens.push(Token { kind: TokenKind::Op(op.to_string()), pos: i });
            i += len;
            continue;
        }
        if matches!(ch, '{' | '}' | '(' | ')' | ',' | ':' | ';' | '.' | '?' | '*' | '=' | '<' | '>' | '+' | '-' | '/') {
            tokens.push(Token { kind: TokenKind::Symbol(ch), pos: i });
            i += 1;
            continue;
        }
        return Err(ShaleError::Syntax { pos: i, msg: format!("unexpected char '{ch}'") });
    }
    Ok(tokens)
}

fn read_string(input: &str, start: usize, quote: char) -> Result<(String, usize)> {
    let mut out = String::new();
    let mut chars = input[start + 1..].char_indices();
    while let Some((offset, ch)) = chars.next() {
        if ch == '\\' {
            let (_, escaped) = chars.next().ok_or_else(|| ShaleError::Syntax {
                pos: start,
                msg: "unterminated escape".into(),
            })?;
            out.push(escaped);
            continue;
        }
        if ch == quote {
            return Ok((out, start + 1 + offset + ch.len_utf8()));
        }
        out.push(ch);
    }
    Err(ShaleError::Syntax { pos: start, msg: "unterminated string".into() })
}

fn match_two_char_op(s: &str) -> Option<(&'static str, usize)> {
    for op in ["!=", "<=", ">=", "<>"] {
        if s.starts_with(op) {
            return Some((op, 2));
        }
    }
    None
}
