// src/compiler/lexer/token.rs
#[derive(Debug, PartialEq, Clone)]
pub enum Token {
    Let, Mut, Fn, Async, Print, If, Else, Return,
    EqualEqual, LessThan, GreaterThan,
    Identifier(String), 
    Number(f64),
    StringLiteral(String), // FIXED: Added String support
    Assign, Plus, Minus, Asterisk, Slash,
    OpenParen, CloseParen, OpenBrace, CloseBrace, Comma,
    OpenBracket, CloseBracket, // FIXED: Added Array bracket support
    EOF,
}