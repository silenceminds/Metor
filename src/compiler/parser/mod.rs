// src/compiler/parser/mod.rs
use crate::compiler::lexer::token::Token;

#[derive(Debug, Clone, PartialEq)]
pub enum Operator { Add, Subtract, Multiply, Divide, Equal, LessThan, GreaterThan }

#[derive(Debug, Clone, PartialEq)]
pub enum Expression {
    Number(f64),
    StringLiteral(String),      
    Array(Vec<Expression>),     
    Identifier(String),
    BinaryOp(Box<Expression>, Operator, Box<Expression>),
    Call(String, Vec<Expression>),
}

#[derive(Debug, Clone, PartialEq)]
pub enum Statement {
    LetDeclaration { is_mutable: bool, name: String, value: Expression },
    Assignment { name: String, value: Expression },
    Print(Expression),
    If { condition: Expression, then_branch: Vec<Statement>, else_branch: Option<Vec<Statement>> },
    FunctionDef { name: String, args: Vec<String>, body: Vec<Statement> },
    Return(Expression),
    ExpressionStatement(Expression), // FIX: Added standalone function calls
}

pub struct Parser { tokens: Vec<Token>, pos: usize }

impl Parser {
    pub fn new(tokens: Vec<Token>) -> Self { Parser { tokens, pos: 0 } }
    fn current_token(&self) -> Option<&Token> { self.tokens.get(self.pos) }
    fn advance(&mut self) { self.pos += 1; }

    pub fn parse(&mut self) -> Result<Vec<Statement>, String> {
        let mut statements = Vec::new();
        while self.pos < self.tokens.len() {
            if self.current_token() == Some(&Token::EOF) { break; }
            statements.push(self.parse_statement()?);
        }
        Ok(statements)
    }

    fn parse_statement(&mut self) -> Result<Statement, String> {
        match self.current_token() {
            Some(Token::Let) => self.parse_let_statement(),
            Some(Token::Print) => self.parse_print_statement(),
            Some(Token::If) => self.parse_if_statement(),
            Some(Token::Fn) => self.parse_function_def(),
            Some(Token::Return) => self.parse_return_statement(),
            Some(Token::Identifier(_)) => {
                // FIX: Lookahead to see if it's an assignment or a standalone function call!
                if self.tokens.get(self.pos + 1) == Some(&Token::Assign) {
                    self.parse_assignment()
                } else {
                    Ok(Statement::ExpressionStatement(self.parse_expression()?))
                }
            },
            _ => Err(format!("Unexpected token: {:?}", self.current_token())),
        }
    }

    fn parse_function_def(&mut self) -> Result<Statement, String> {
        self.advance();
        let name = match self.current_token() { Some(Token::Identifier(n)) => n.clone(), _ => return Err("Expected function name".into()) };
        self.advance();
        if self.current_token() != Some(&Token::OpenParen) { return Err("Expected '('".into()); }
        self.advance();
        
        let mut args = Vec::new();
        if self.current_token() != Some(&Token::CloseParen) {
            loop {
                if let Some(Token::Identifier(arg_name)) = self.current_token() { args.push(arg_name.clone()); self.advance(); } 
                else { return Err("Expected argument name".into()); }
                if self.current_token() == Some(&Token::Comma) { self.advance(); } else { break; }
            }
        }
        if self.current_token() != Some(&Token::CloseParen) { return Err("Expected ')'".into()); }
        self.advance();
        
        if self.current_token() != Some(&Token::OpenBrace) { return Err("Expected '{'".into()); }
        let body = self.parse_block()?;
        Ok(Statement::FunctionDef { name, args, body })
    }

    fn parse_return_statement(&mut self) -> Result<Statement, String> {
        self.advance(); Ok(Statement::Return(self.parse_expression()?))
    }

    fn parse_if_statement(&mut self) -> Result<Statement, String> {
        self.advance();
        let condition = self.parse_expression()?;
        if self.current_token() != Some(&Token::OpenBrace) { return Err("Expected '{'".into()); }
        let then_branch = self.parse_block()?;
        let mut else_branch = None;
        if self.current_token() == Some(&Token::Else) {
            self.advance();
            if self.current_token() != Some(&Token::OpenBrace) { return Err("Expected '{'".into()); }
            else_branch = Some(self.parse_block()?);
        }
        Ok(Statement::If { condition, then_branch, else_branch })
    }

    fn parse_block(&mut self) -> Result<Vec<Statement>, String> {
        self.advance();
        let mut stmts = Vec::new();
        while let Some(tok) = self.current_token() {
            if *tok == Token::CloseBrace { self.advance(); break; }
            stmts.push(self.parse_statement()?);
        }
        Ok(stmts)
    }

    fn parse_print_statement(&mut self) -> Result<Statement, String> {
        self.advance(); Ok(Statement::Print(self.parse_expression()?))
    }

    fn parse_let_statement(&mut self) -> Result<Statement, String> {
        self.advance(); 
        let mut is_mutable = false;
        if let Some(Token::Mut) = self.current_token() { is_mutable = true; self.advance(); }
        let name = match self.current_token() { Some(Token::Identifier(n)) => n.clone(), _ => return Err("Expected identifier".into()) };
        self.advance();
        if self.current_token() == Some(&Token::Assign) { self.advance(); }
        Ok(Statement::LetDeclaration { is_mutable, name, value: self.parse_expression()? })
    }

    fn parse_assignment(&mut self) -> Result<Statement, String> {
        let name = match self.current_token() { Some(Token::Identifier(n)) => n.clone(), _ => return Err("Expected identifier".into()) };
        self.advance();
        if self.current_token() == Some(&Token::Assign) { self.advance(); }
        Ok(Statement::Assignment { name, value: self.parse_expression()? })
    }

    fn parse_expression(&mut self) -> Result<Expression, String> {
        let mut left = self.parse_math()?;
        while let Some(tok) = self.current_token() {
            if *tok == Token::EqualEqual || *tok == Token::LessThan || *tok == Token::GreaterThan {
                let op = match tok { Token::EqualEqual=>Operator::Equal, Token::LessThan=>Operator::LessThan, Token::GreaterThan=>Operator::GreaterThan, _=>unreachable!() };
                self.advance(); left = Expression::BinaryOp(Box::new(left), op, Box::new(self.parse_math()?));
            } else { break; }
        }
        Ok(left)
    }
    fn parse_math(&mut self) -> Result<Expression, String> {
        let mut left = self.parse_term()?;
        while let Some(tok) = self.current_token() {
            if *tok == Token::Plus || *tok == Token::Minus {
                let op = if *tok == Token::Plus { Operator::Add } else { Operator::Subtract };
                self.advance(); left = Expression::BinaryOp(Box::new(left), op, Box::new(self.parse_term()?));
            } else { break; }
        }
        Ok(left)
    }
    fn parse_term(&mut self) -> Result<Expression, String> {
        let mut left = self.parse_factor()?;
        while let Some(tok) = self.current_token() {
            if *tok == Token::Asterisk || *tok == Token::Slash {
                let op = if *tok == Token::Asterisk { Operator::Multiply } else { Operator::Divide };
                self.advance(); left = Expression::BinaryOp(Box::new(left), op, Box::new(self.parse_factor()?));
            } else { break; }
        }
        Ok(left)
    }

    fn parse_factor(&mut self) -> Result<Expression, String> {
        match self.current_token() {
            Some(Token::Number(n)) => { let val = *n; self.advance(); Ok(Expression::Number(val)) }
            Some(Token::StringLiteral(s)) => { let val = s.clone(); self.advance(); Ok(Expression::StringLiteral(val)) }
            Some(Token::OpenBracket) => {
                self.advance();
                let mut elements = Vec::new();
                if self.current_token() != Some(&Token::CloseBracket) {
                    loop {
                        elements.push(self.parse_expression()?);
                        if self.current_token() == Some(&Token::Comma) { self.advance(); } else { break; }
                    }
                }
                if self.current_token() != Some(&Token::CloseBracket) { return Err("Expected ']'".into()); }
                self.advance();
                Ok(Expression::Array(elements))
            }
            Some(Token::Identifier(n)) => {
                let name = n.clone(); self.advance();
                if self.current_token() == Some(&Token::OpenParen) {
                    self.advance();
                    let mut args = Vec::new();
                    if self.current_token() != Some(&Token::CloseParen) {
                        loop {
                            args.push(self.parse_expression()?);
                            if self.current_token() == Some(&Token::Comma) { self.advance(); } else { break; }
                        }
                    }
                    if self.current_token() != Some(&Token::CloseParen) { return Err("Expected ')'".into()); }
                    self.advance();
                    Ok(Expression::Call(name, args))
                } else { Ok(Expression::Identifier(name)) }
            }
            _ => Err("Expected a number, string, array, or identifier".into()),
        }
    }
}