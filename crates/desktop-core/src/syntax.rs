//! Multi-language source syntax tokenizer (with UTF-16 ranges for AppKit) and LCS intra-line word diff.

use std::collections::HashSet;
use std::sync::OnceLock;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SyntaxLanguage {
    Rust,
    TypeScript,
    JavaScript,
    Json,
    Toml,
    Yaml,
    Css,
    Html,
    Python,
    Shell,
    Markdown,
    Sql,
    Plain,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum TokenKind {
    Keyword,
    String,
    Comment,
    Number,
    Type,
    Function,
    Plain,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct TokenSpan {
    pub utf16_start: usize,
    pub utf16_len: usize,
    pub kind: TokenKind,
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct WordSpan {
    pub text: String,
    pub changed: bool,
}

fn keywords() -> &'static HashSet<&'static str> {
    static SET: OnceLock<HashSet<&'static str>> = OnceLock::new();
    SET.get_or_init(|| {
        [
            "fn",
            "let",
            "const",
            "var",
            "function",
            "return",
            "if",
            "else",
            "for",
            "while",
            "loop",
            "match",
            "case",
            "switch",
            "break",
            "continue",
            "import",
            "from",
            "export",
            "default",
            "class",
            "type",
            "interface",
            "pub",
            "struct",
            "enum",
            "impl",
            "trait",
            "async",
            "await",
            "use",
            "mod",
            "mut",
            "self",
            "super",
            "crate",
            "true",
            "false",
            "null",
            "undefined",
            "nil",
            "try",
            "catch",
            "finally",
            "throw",
            "new",
            "in",
            "of",
            "typeof",
            "instanceof",
            "void",
            "as",
            "def",
            "elif",
            "with",
            "yield",
            "lambda",
            "select",
            "where",
            "insert",
            "update",
            "delete",
            "where",
            "pub(crate)",
        ]
        .into_iter()
        .collect()
    })
}

#[must_use]
pub fn detect_language(path: &str) -> SyntaxLanguage {
    match path
        .rsplit('.')
        .next()
        .unwrap_or("")
        .to_ascii_lowercase()
        .as_str()
    {
        "rs" => SyntaxLanguage::Rust,
        "ts" | "tsx" => SyntaxLanguage::TypeScript,
        "js" | "jsx" | "mjs" | "cjs" => SyntaxLanguage::JavaScript,
        "json" => SyntaxLanguage::Json,
        "toml" => SyntaxLanguage::Toml,
        "yaml" | "yml" => SyntaxLanguage::Yaml,
        "css" => SyntaxLanguage::Css,
        "html" | "htm" => SyntaxLanguage::Html,
        "py" => SyntaxLanguage::Python,
        "sh" | "bash" | "zsh" => SyntaxLanguage::Shell,
        "md" => SyntaxLanguage::Markdown,
        "sql" => SyntaxLanguage::Sql,
        _ => SyntaxLanguage::Plain,
    }
}

/// Tokenizes `text` into UTF-16 highlight spans (skipping `TokenKind::Plain` spans).
#[must_use]
pub fn tokenize_utf16(text: &str, _lang: SyntaxLanguage) -> Vec<TokenSpan> {
    let mut out = Vec::new();
    let mut line_utf16_offset = 0_usize;
    for raw_line in text.split_inclusive('\n') {
        let line = raw_line.strip_suffix('\n').unwrap_or(raw_line);
        let bytes = line.as_bytes();
        let mut i = 0_usize;
        let mut utf16_col = 0_usize;

        while i < line.len() {
            if line[i..].starts_with("//") || bytes[i] == b'#' {
                let len_u16 = line[i..].encode_utf16().count();
                if len_u16 > 0 {
                    out.push(TokenSpan {
                        utf16_start: line_utf16_offset + utf16_col,
                        utf16_len: len_u16,
                        kind: TokenKind::Comment,
                    });
                }
                break;
            }
            let ch = line[i..].chars().next().expect("valid utf8 boundary");
            if ch == '"' || ch == '\'' || ch == '`' {
                let start_i = i;
                let quote = ch;
                i += ch.len_utf8();
                let mut escaped = false;
                while i < line.len() {
                    let c = line[i..].chars().next().expect("valid utf8");
                    i += c.len_utf8();
                    if !escaped && c == quote {
                        break;
                    }
                    escaped = !escaped && c == '\\';
                }
                let u16_len = line[start_i..i].encode_utf16().count();
                out.push(TokenSpan {
                    utf16_start: line_utf16_offset + utf16_col,
                    utf16_len: u16_len,
                    kind: TokenKind::String,
                });
                utf16_col += u16_len;
                continue;
            }
            if ch.is_ascii_digit()
                && (i == 0
                    || !(bytes[i - 1].is_ascii_alphanumeric()
                        || bytes[i - 1] == b'_'
                        || bytes[i - 1] == b'$'))
            {
                let start_i = i;
                while i < line.len()
                    && (bytes[i].is_ascii_alphanumeric() || matches!(bytes[i], b'.' | b'_'))
                {
                    i += 1;
                }
                let u16_len = line[start_i..i].encode_utf16().count();
                out.push(TokenSpan {
                    utf16_start: line_utf16_offset + utf16_col,
                    utf16_len: u16_len,
                    kind: TokenKind::Number,
                });
                utf16_col += u16_len;
                continue;
            }
            if ch.is_ascii_alphabetic() || ch == '_' || ch == '$' {
                let start_i = i;
                while i < line.len()
                    && (bytes[i].is_ascii_alphanumeric() || bytes[i] == b'_' || bytes[i] == b'$')
                {
                    i += 1;
                }
                let word = &line[start_i..i];
                let kind = if keywords().contains(word) {
                    TokenKind::Keyword
                } else if word.chars().next().is_some_and(|c| c.is_ascii_uppercase()) {
                    TokenKind::Type
                } else if i < line.len() && bytes[i] == b'(' {
                    TokenKind::Function
                } else {
                    TokenKind::Plain
                };
                let u16_len = word.encode_utf16().count();
                if kind != TokenKind::Plain {
                    out.push(TokenSpan {
                        utf16_start: line_utf16_offset + utf16_col,
                        utf16_len: u16_len,
                        kind,
                    });
                }
                utf16_col += u16_len;
                continue;
            }
            let u16 = ch.len_utf16();
            utf16_col += u16;
            i += ch.len_utf8();
        }
        line_utf16_offset += raw_line.encode_utf16().count();
    }
    out
}

/// Computes intra-line word diff spans matching `word-diff.ts`.
#[must_use]
pub fn compute_intra_line_diff(old_line: &str, new_line: &str) -> (Vec<WordSpan>, Vec<WordSpan>) {
    let old_text = old_line.strip_prefix('-').unwrap_or(old_line);
    let new_text = new_line.strip_prefix('+').unwrap_or(new_line);
    let old_tokens = split_words(old_text);
    let new_tokens = split_words(new_text);
    let common = compute_lcs(&old_tokens, &new_tokens);

    (
        mark_spans(&old_tokens, &common),
        mark_spans(&new_tokens, &common),
    )
}

fn mark_spans<'a>(tokens: &[&'a str], common: &[&'a str]) -> Vec<WordSpan> {
    let mut c_idx = 0_usize;
    let mut out = Vec::with_capacity(tokens.len());
    for &tok in tokens {
        if c_idx < common.len() && tok == common[c_idx] {
            out.push(WordSpan {
                text: tok.to_owned(),
                changed: false,
            });
            c_idx += 1;
        } else {
            out.push(WordSpan {
                text: tok.to_owned(),
                changed: true,
            });
        }
    }
    out
}

fn split_words(text: &str) -> Vec<&str> {
    let mut out = Vec::new();
    let mut i = 0_usize;
    while i < text.len() {
        let ch = text[i..].chars().next().expect("utf8");
        let start = i;
        i += ch.len_utf8();
        let class = char_class(ch);
        while i < text.len() {
            let next = text[i..].chars().next().expect("utf8");
            if char_class(next) != class {
                break;
            }
            i += next.len_utf8();
        }
        out.push(&text[start..i]);
    }
    out
}

fn char_class(ch: char) -> u8 {
    if ch.is_alphanumeric() || ch == '_' {
        0
    } else if ch.is_whitespace() {
        1
    } else {
        2
    }
}

fn compute_lcs<'a>(a: &[&'a str], b: &[&'a str]) -> Vec<&'a str> {
    let m = a.len();
    let n = b.len();
    if m == 0 || n == 0 || m * n > 250_000 {
        return Vec::new();
    }
    let mut dp = vec![vec![0_usize; n + 1]; m + 1];
    for i in 0..m {
        for j in 0..n {
            dp[i + 1][j + 1] = if a[i] == b[j] {
                dp[i][j] + 1
            } else {
                dp[i + 1][j].max(dp[i][j + 1])
            };
        }
    }
    let mut lcs = Vec::new();
    let (mut i, mut j) = (m, n);
    while i > 0 && j > 0 {
        if a[i - 1] == b[j - 1] {
            lcs.push(a[i - 1]);
            i -= 1;
            j -= 1;
        } else if dp[i - 1][j] >= dp[i][j - 1] {
            i -= 1;
        } else {
            j -= 1;
        }
    }
    lcs.reverse();
    lcs
}

#[cfg(test)]
mod tests {
    use super::{
        SyntaxLanguage, TokenKind, compute_intra_line_diff, detect_language, tokenize_utf16,
    };

    #[test]
    fn detects_languages_highlights_and_diffs_words() {
        assert_eq!(detect_language("src/main.rs"), SyntaxLanguage::Rust);
        let spans = tokenize_utf16("fn run() { let x = \"hi\"; // ok\n}", SyntaxLanguage::Rust);
        assert!(spans.iter().any(|s| s.kind == TokenKind::Keyword));
        assert!(spans.iter().any(|s| s.kind == TokenKind::String));
        assert!(spans.iter().any(|s| s.kind == TokenKind::Comment));

        let (old_sp, new_sp) = compute_intra_line_diff("-let x = 1;", "+let y = 1;");
        assert!(old_sp.iter().any(|s| s.changed && s.text == "x"));
        assert!(new_sp.iter().any(|s| s.changed && s.text == "y"));
    }
}
