// src/compiler/lexer/token.rs

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Span {
    pub line: usize,
    pub col: usize,
}

impl Span {
    pub fn new(line: usize, col: usize) -> Self {
        Self { line, col }
    }
}

#[derive(Debug, Clone, PartialEq)]
pub struct SpannedToken {
    pub token: Token,
    pub span: Span,
}

#[derive(Debug, PartialEq, Clone)]
pub enum Token {
    // Declarations & bindings
    Let,
    Mut,
    Const,
    Fn,
    Pub,
    Async,
    Print,
    Return,

    // Control flow
    If,
    Else,
    While,
    For,
    In,
    Break,
    Continue,

    // Architecture: Component-divided app format, security & power
    Component,
    App,
    Import,
    Use,
    Allow,
    Deny,
    Route,
    Power,
    Rule,

    // Literals & Identifiers
    True,
    False,
    Identifier(String),
    Number(f64),
    StringLiteral(String),

    // Comparison & logical operators
    EqualEqual,
    NotEqual,
    LessThan,
    LessEqual,
    GreaterThan,
    GreaterEqual,
    AndAnd,
    OrOr,
    Bang,

    // Assignment & arithmetic
    Assign,
    FatArrow,
    Plus,
    Minus,
    Asterisk,
    Slash,
    Percent,

    // Delimiters & punctuation
    OpenParen,
    CloseParen,
    OpenBrace,
    CloseBrace,
    OpenBracket,
    CloseBracket,
    Comma,
    Colon,
    Semicolon,
    Dot,

    EOF,
}
