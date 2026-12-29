// src/compiler/lexer/mod.rs
pub mod token;
pub use token::{Span, SpannedToken, Token};

pub struct Lexer<'a> {
    input: std::str::Chars<'a>,
    current_char: Option<char>,
    line: usize,
    col: usize,
}

/// Tokenize a Metor source string into a stream ending with `Token::EOF`.
#[allow(dead_code)]
pub fn tokenize(input: &str) -> Result<Vec<Token>, String> {
    Ok(tokenize_spanned(input)?
        .into_iter()
        .map(|s| s.token)
        .collect())
}

/// Tokenize a Metor source string with line/column source spans.
pub fn tokenize_spanned(input: &str) -> Result<Vec<SpannedToken>, String> {
    let mut lexer = Lexer::new(input);
    let mut tokens = Vec::new();
    loop {
        let tok = lexer.next_spanned_token()?;
        let is_eof = tok.token == Token::EOF;
        tokens.push(tok);
        if is_eof {
            break;
        }
    }
    Ok(tokens)
}

impl<'a> Lexer<'a> {
    pub fn new(input: &'a str) -> Self {
        let mut lexer = Lexer {
            input: input.chars(),
            current_char: None,
            line: 1,
            col: 0,
        };
        lexer.advance();
        lexer
    }

    fn current_span(&self) -> Span {
        Span::new(self.line, self.col.max(1))
    }

    fn advance(&mut self) {
        self.current_char = self.input.next();
        if let Some(c) = self.current_char {
            if c == '\n' {
                self.line += 1;
                self.col = 0;
            } else {
                self.col += 1;
            }
        }
    }

    fn peek(&self) -> Option<char> {
        self.input.clone().next()
    }

    fn skip_whitespace(&mut self) {
        while let Some(c) = self.current_char {
            if c.is_whitespace() {
                self.advance();
            } else {
                break;
            }
        }
    }

    fn skip_line_comment(&mut self) {
        while let Some(c) = self.current_char {
            if c == '\n' {
                self.advance();
                break;
            }
            self.advance();
        }
    }

    fn skip_block_comment(&mut self) -> Result<(), String> {
        let start = self.current_span();
        while let Some(c) = self.current_char {
            if c == '*' && self.peek() == Some('/') {
                self.advance();
                self.advance();
                return Ok(());
            }
            self.advance();
        }
        Err(format!(
            "Unterminated block comment starting at line {}, col {}",
            start.line, start.col
        ))
    }

    fn lex_identifier_or_keyword(&mut self) -> Token {
        let mut id = String::new();
        while let Some(c) = self.current_char {
            if c.is_alphanumeric() || c == '_' {
                id.push(c);
                self.advance();
            } else {
                break;
            }
        }
        match id.as_str() {
            "let" => Token::Let,
            "mut" => Token::Mut,
            "const" => Token::Const,
            "fn" => Token::Fn,
            "pub" => Token::Pub,
            "async" => Token::Async,
            "print" => Token::Print,
            "return" => Token::Return,
            "if" => Token::If,
            "else" => Token::Else,
            "while" => Token::While,
            "for" => Token::For,
            "in" => Token::In,
            "break" => Token::Break,
            "continue" => Token::Continue,
            "component" => Token::Component,
            "app" => Token::App,
            "import" => Token::Import,
            "use" => Token::Use,
            "allow" => Token::Allow,
            "deny" => Token::Deny,
            "route" => Token::Route,
            "power" => Token::Power,
            "rule" => Token::Rule,
            "true" => Token::True,
            "false" => Token::False,
            _ => Token::Identifier(id),
        }
    }

    fn lex_number(&mut self) -> Result<Token, String> {
        let span = self.current_span();
        let mut num_str = String::new();
        let mut seen_dot = false;
        while let Some(c) = self.current_char {
            if c.is_ascii_digit() {
                num_str.push(c);
                self.advance();
            } else if c == '_' {
                self.advance();
            } else if c == '.' && !seen_dot {
                if !self.peek().is_some_and(|next| next.is_ascii_digit()) {
                    break;
                }
                seen_dot = true;
                num_str.push(c);
                self.advance();
            } else {
                break;
            }
        }
        num_str.parse::<f64>().map(Token::Number).map_err(|_| {
            format!(
                "Invalid numeric literal '{}' at line {}, col {}",
                num_str, span.line, span.col
            )
        })
    }

    fn lex_string(&mut self) -> Result<Token, String> {
        let start = self.current_span();
        self.advance(); // consume opening quote
        let mut string_val = String::new();
        while let Some(sc) = self.current_char {
            if sc == '"' {
                self.advance();
                return Ok(Token::StringLiteral(string_val));
            }
            if sc == '\\' {
                self.advance();
                let esc = self.current_char.ok_or_else(|| {
                    format!(
                        "Unterminated escape sequence in string literal at line {}, col {}",
                        start.line, start.col
                    )
                })?;
                match esc {
                    'n' => string_val.push('\n'),
                    'r' => string_val.push('\r'),
                    't' => string_val.push('\t'),
                    '0' => string_val.push('\0'),
                    '\\' => string_val.push('\\'),
                    '"' => string_val.push('"'),
                    _ => string_val.push(esc),
                }
            } else {
                string_val.push(sc);
            }
            self.advance();
        }
        Err(format!(
            "Unterminated string literal starting at line {}, col {}",
            start.line, start.col
        ))
    }

    pub fn next_spanned_token(&mut self) -> Result<SpannedToken, String> {
        loop {
            self.skip_whitespace();
            let span = self.current_span();
            let Some(c) = self.current_char else {
                return Ok(SpannedToken {
                    token: Token::EOF,
                    span,
                });
            };
            let token = match c {
                '/' => {
                    if self.peek() == Some('/') {
                        self.advance();
                        self.advance();
                        self.skip_line_comment();
                        continue;
                    }
                    if self.peek() == Some('*') {
                        self.advance();
                        self.advance();
                        self.skip_block_comment()?;
                        continue;
                    }
                    self.advance();
                    Token::Slash
                }
                '=' => {
                    self.advance();
                    if self.current_char == Some('=') {
                        self.advance();
                        Token::EqualEqual
                    } else if self.current_char == Some('>') {
                        self.advance();
                        Token::FatArrow
                    } else {
                        Token::Assign
                    }
                }
                '!' => {
                    self.advance();
                    if self.current_char == Some('=') {
                        self.advance();
                        Token::NotEqual
                    } else {
                        Token::Bang
                    }
                }
                '<' => {
                    self.advance();
                    if self.current_char == Some('=') {
                        self.advance();
                        Token::LessEqual
                    } else {
                        Token::LessThan
                    }
                }
                '>' => {
                    self.advance();
                    if self.current_char == Some('=') {
                        self.advance();
                        Token::GreaterEqual
                    } else {
                        Token::GreaterThan
                    }
                }
                '&' => {
                    if self.peek() == Some('&') {
                        self.advance();
                        self.advance();
                        Token::AndAnd
                    } else {
                        return Err(format!(
                            "Unexpected character '&' at line {}, col {} (did you mean '&&'?)",
                            span.line, span.col
                        ));
                    }
                }
                '|' => {
                    if self.peek() == Some('|') {
                        self.advance();
                        self.advance();
                        Token::OrOr
                    } else {
                        return Err(format!(
                            "Unexpected character '|' at line {}, col {} (did you mean '||'?)",
                            span.line, span.col
                        ));
                    }
                }
                '+' => {
                    self.advance();
                    Token::Plus
                }
                '-' => {
                    self.advance();
                    Token::Minus
                }
                '*' => {
                    self.advance();
                    Token::Asterisk
                }
                '%' => {
                    self.advance();
                    Token::Percent
                }
                '(' => {
                    self.advance();
                    Token::OpenParen
                }
                ')' => {
                    self.advance();
                    Token::CloseParen
                }
                '{' => {
                    self.advance();
                    Token::OpenBrace
                }
                '}' => {
                    self.advance();
                    Token::CloseBrace
                }
                '[' => {
                    self.advance();
                    Token::OpenBracket
                }
                ']' => {
                    self.advance();
                    Token::CloseBracket
                }
                ',' => {
                    self.advance();
                    Token::Comma
                }
                ':' => {
                    self.advance();
                    Token::Colon
                }
                ';' => {
                    self.advance();
                    Token::Semicolon
                }
                '.' => {
                    self.advance();
                    Token::Dot
                }
                '"' => self.lex_string()?,
                _ if c.is_alphabetic() || c == '_' => self.lex_identifier_or_keyword(),
                _ if c.is_ascii_digit() => self.lex_number()?,
                _ => {
                    return Err(format!(
                        "Unexpected character '{}' at line {}, col {}",
                        c, span.line, span.col
                    ));
                }
            };
            return Ok(SpannedToken { token, span });
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn rejects_unterminated_string() {
        let err = tokenize("let s = \"unclosed").unwrap_err();
        assert!(err.contains("Unterminated string"));
    }

    #[test]
    fn rejects_unexpected_character() {
        let err = tokenize("let x = @").unwrap_err();
        assert!(err.contains("Unexpected character '@'"));
    }

    #[test]
    fn tokenizes_escape_sequences_and_decimals() {
        let tokens = tokenize("let x = 3.14\nprint \"a\\r\\n\\\"b\\\"\"").unwrap();
        assert_eq!(tokens[3], Token::Number(3.14));
        assert_eq!(tokens[5], Token::StringLiteral("a\r\n\"b\"".to_string()));
    }

    #[test]
    fn tokenizes_component_app_and_operators() {
        let src = r#"
component Health [net] {
    pub fn check() => "ok"
}
if a != b && c <= d || !e { return true }
"#;
        let tokens = tokenize(src).unwrap();
        assert!(tokens.contains(&Token::Component));
        assert!(tokens.contains(&Token::Pub));
        assert!(tokens.contains(&Token::FatArrow));
        assert!(tokens.contains(&Token::NotEqual));
        assert!(tokens.contains(&Token::AndAnd));
        assert!(tokens.contains(&Token::LessEqual));
        assert!(tokens.contains(&Token::OrOr));
        assert!(tokens.contains(&Token::Bang));
        assert!(tokens.contains(&Token::True));
    }

    #[test]
    fn skips_block_comments() {
        let tokens = tokenize("/* header\ncomment */ let x = 1").unwrap();
        assert_eq!(tokens[0], Token::Let);
    }
}
