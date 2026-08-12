// src/compiler/lexer/mod.rs
pub mod token;
use token::Token;

pub struct Lexer<'a> {
    input: std::str::Chars<'a>,
    current_char: Option<char>,
}

impl<'a> Lexer<'a> {
    pub fn new(input: &'a str) -> Self {
        let mut lexer = Lexer { input: input.chars(), current_char: None };
        lexer.advance(); lexer
    }
    fn advance(&mut self) { self.current_char = self.input.next(); }
    fn peek(&self) -> Option<char> { self.input.clone().next() }
    fn skip_whitespace(&mut self) {
        while let Some(c) = self.current_char {
            if c.is_whitespace() { self.advance(); } else { break; }
        }
    }
    fn skip_comment(&mut self) {
        while let Some(c) = self.current_char {
            if c == '\n' { self.advance(); break; }
            self.advance();
        }
    }
    fn lex_identifier_or_keyword(&mut self) -> Token {
        let mut id = String::new();
        while let Some(c) = self.current_char {
            if c.is_alphanumeric() || c == '_' { id.push(c); self.advance(); } else { break; }
        }
        match id.as_str() {
            "let" => Token::Let, "mut" => Token::Mut, "fn" => Token::Fn,
            "async" => Token::Async, "print" => Token::Print, "if" => Token::If,
            "else" => Token::Else, "return" => Token::Return,
            _ => Token::Identifier(id),
        }
    }
    fn lex_number(&mut self) -> Token {
        let mut num_str = String::new();
        while let Some(c) = self.current_char {
            if c.is_numeric() || c == '.' { num_str.push(c); self.advance(); } else { break; }
        }
        Token::Number(num_str.parse::<f64>().unwrap_or(0.0))
    }
    pub fn next_token(&mut self) -> Token {
        loop {
            self.skip_whitespace();
            if let Some(c) = self.current_char {
                match c {
                    '/' => {
                        if self.peek() == Some('/') { self.advance(); self.advance(); self.skip_comment(); continue; } 
                        else { self.advance(); return Token::Slash; }
                    }
                    '=' => {
                        if self.peek() == Some('=') { self.advance(); self.advance(); return Token::EqualEqual; }
                        self.advance(); return Token::Assign; 
                    }
                    '<' => { self.advance(); return Token::LessThan; }
                    '>' => { self.advance(); return Token::GreaterThan; }
                    '+' => { self.advance(); return Token::Plus; }
                    '-' => { self.advance(); return Token::Minus; }
                    '*' => { self.advance(); return Token::Asterisk; }
                    '(' => { self.advance(); return Token::OpenParen; }
                    ')' => { self.advance(); return Token::CloseParen; }
                    '{' => { self.advance(); return Token::OpenBrace; }
                    '}' => { self.advance(); return Token::CloseBrace; }
                    '[' => { self.advance(); return Token::OpenBracket; } 
                    ']' => { self.advance(); return Token::CloseBracket; } 
                    ',' => { self.advance(); return Token::Comma; }
                    '"' => { 
                        self.advance();
                        let mut string_val = String::new();
                        while let Some(sc) = self.current_char {
                            if sc == '"' { self.advance(); break; }
                            // FIX: Handle \r and \n for HTTP headers
                            if sc == '\\' {
                                self.advance();
                                if let Some(esc) = self.current_char {
                                    match esc {
                                        'n' => string_val.push('\n'),
                                        'r' => string_val.push('\r'),
                                        't' => string_val.push('\t'),
                                        '\\' => string_val.push('\\'),
                                        '"' => string_val.push('"'),
                                        _ => string_val.push(esc),
                                    }
                                }
                            } else {
                                string_val.push(sc);
                            }
                            self.advance();
                        }
                        return Token::StringLiteral(string_val);
                    }
                    _ if c.is_alphabetic() => return self.lex_identifier_or_keyword(),
                    _ if c.is_numeric() => return self.lex_number(),
                    _ => { self.advance(); eprintln!("[Lexer Error] Skipping: '{}'", c); }
                }
            } else { return Token::EOF; }
        }
    }
}