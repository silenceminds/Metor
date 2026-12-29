// src/compiler/parser/mod.rs
use crate::compiler::lexer::token::{Span, SpannedToken, Token};

#[derive(Debug, Clone, PartialEq)]
pub enum TypeAnnotation {
    Num,
    Str,
    Bool,
    Array,
    Void,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Operator {
    Add,
    Subtract,
    Multiply,
    Divide,
    Modulo,
    Equal,
    NotEqual,
    LessThan,
    LessEqual,
    GreaterThan,
    GreaterEqual,
    And,
    Or,
}

#[derive(Debug, Clone, PartialEq)]
pub enum UnaryOp {
    Negate,
    Not,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Expression {
    Number(f64),
    Bool(bool),
    StringLiteral(String),
    Array(Vec<Expression>),
    Identifier(String),
    Index(Box<Expression>, Box<Expression>),
    Unary(UnaryOp, Box<Expression>),
    BinaryOp(Box<Expression>, Operator, Box<Expression>),
    Call(String, Vec<Expression>),
    MemberCall {
        object: String,
        method: String,
        args: Vec<Expression>,
    },
}

#[derive(Debug, Clone, PartialEq)]
pub struct Param {
    pub name: String,
    pub ty: Option<TypeAnnotation>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct RouteDecl {
    pub method: String,
    pub path: String,
    pub target_component: Option<String>,
    pub target_fn: String,
    pub span: Span,
}

#[derive(Debug, Clone, PartialEq)]
pub enum ConfigValue {
    String(String),
    Number(f64),
    Bool(bool),
    List(Vec<String>),
}

#[derive(Debug, Clone, PartialEq)]
pub struct ConfigEntry {
    pub key: String,
    pub value: ConfigValue,
}

#[derive(Debug, Clone, PartialEq)]
pub enum Statement {
    Import {
        target: String,
        span: Span,
    },
    ComponentDecl {
        name: String,
        capabilities: Vec<String>,
        denied: Vec<String>,
        body: Vec<Statement>,
        span: Span,
        end_line: usize,
    },
    AppDecl {
        name: String,
        routes: Vec<RouteDecl>,
        capabilities: Vec<String>,
        denied: Vec<String>,
        body: Vec<Statement>,
        span: Span,
    },
    PowerConfig {
        entries: Vec<ConfigEntry>,
        span: Span,
    },
    RuleDecl {
        name: String,
        entries: Vec<ConfigEntry>,
        span: Span,
    },
    AllowCap {
        cap: String,
        span: Span,
    },
    DenyCap {
        cap: String,
        span: Span,
    },
    Route(RouteDecl),
    LetDeclaration {
        is_mutable: bool,
        is_const: bool,
        name: String,
        ty: Option<TypeAnnotation>,
        value: Expression,
    },
    Assignment {
        name: String,
        value: Expression,
    },
    Print(Expression),
    If {
        condition: Expression,
        then_branch: Vec<Statement>,
        else_branch: Option<Vec<Statement>>,
    },
    While {
        condition: Expression,
        body: Vec<Statement>,
    },
    For {
        var: String,
        iterable: Expression,
        body: Vec<Statement>,
    },
    Break,
    Continue,
    FunctionDef {
        is_pub: bool,
        is_async: bool,
        name: String,
        params: Vec<Param>,
        return_type: Option<TypeAnnotation>,
        body: Vec<Statement>,
        span: Span,
    },
    Return(Option<Expression>),
    ExpressionStatement(Expression),
}

pub struct Parser {
    tokens: Vec<SpannedToken>,
    pos: usize,
}

impl Parser {
    /// Create a parser from plain tokens (synthesizing sequential spans).
    #[allow(dead_code)]
    pub fn new(tokens: Vec<Token>) -> Self {
        let spanned = tokens
            .into_iter()
            .enumerate()
            .map(|(i, token)| SpannedToken {
                token,
                span: Span::new(1, i + 1),
            })
            .collect();
        Parser {
            tokens: spanned,
            pos: 0,
        }
    }

    /// Create a parser from spanned tokens with real line/column locations.
    pub fn new_spanned(tokens: Vec<SpannedToken>) -> Self {
        Parser { tokens, pos: 0 }
    }

    fn current_spanned(&self) -> Option<&SpannedToken> {
        self.tokens.get(self.pos)
    }

    fn current_token(&self) -> Option<&Token> {
        self.current_spanned().map(|s| &s.token)
    }

    fn current_span(&self) -> Span {
        self.current_spanned()
            .map(|s| s.span)
            .unwrap_or_else(|| Span::new(1, 1))
    }

    fn previous_span(&self) -> Span {
        if self.pos > 0 {
            self.tokens
                .get(self.pos - 1)
                .map(|s| s.span)
                .unwrap_or_else(|| Span::new(1, 1))
        } else {
            Span::new(1, 1)
        }
    }

    fn peek_token(&self, offset: usize) -> Option<&Token> {
        self.tokens.get(self.pos + offset).map(|s| &s.token)
    }

    fn advance(&mut self) {
        self.pos += 1;
    }

    fn eat_optional_semicolons(&mut self) {
        while self.current_token() == Some(&Token::Semicolon) {
            self.advance();
        }
    }

    fn expect(&mut self, expected: &Token, label: &str) -> Result<Span, String> {
        if self.current_token() == Some(expected) {
            let span = self.current_span();
            self.advance();
            Ok(span)
        } else {
            let span = self.current_span();
            Err(format!(
                "Expected {} at line {}, col {}, found {:?}",
                label,
                span.line,
                span.col,
                self.current_token()
            ))
        }
    }

    pub fn parse(&mut self) -> Result<Vec<Statement>, String> {
        let mut statements = Vec::new();
        while self.pos < self.tokens.len() {
            self.eat_optional_semicolons();
            if self.current_token() == Some(&Token::EOF) || self.current_token().is_none() {
                break;
            }
            statements.push(self.parse_statement()?);
            self.eat_optional_semicolons();
        }
        Ok(statements)
    }

    fn parse_statement(&mut self) -> Result<Statement, String> {
        let span = self.current_span();
        match self.current_token() {
            Some(Token::Import) | Some(Token::Use) => self.parse_import(),
            Some(Token::Component) => self.parse_component_decl(),
            Some(Token::App) => self.parse_app_decl(),
            Some(Token::Power) => self.parse_power_config(),
            Some(Token::Rule) => self.parse_rule_decl(),
            Some(Token::Allow) => self.parse_allow_cap(),
            Some(Token::Deny) => self.parse_deny_cap(),
            Some(Token::Route) => Ok(Statement::Route(self.parse_route_decl()?)),
            Some(Token::Let) => self.parse_let_statement(false),
            Some(Token::Const) => self.parse_let_statement(true),
            Some(Token::Print) => self.parse_print_statement(),
            Some(Token::If) => self.parse_if_statement(),
            Some(Token::While) => self.parse_while_statement(),
            Some(Token::For) => self.parse_for_statement(),
            Some(Token::Break) => {
                self.advance();
                Ok(Statement::Break)
            }
            Some(Token::Continue) => {
                self.advance();
                Ok(Statement::Continue)
            }
            Some(Token::Pub) => {
                self.advance();
                let is_async = if self.current_token() == Some(&Token::Async) {
                    self.advance();
                    true
                } else {
                    false
                };
                if self.current_token() != Some(&Token::Fn) {
                    return Err(format!(
                        "Expected 'fn' after 'pub' at line {}, col {}",
                        span.line, span.col
                    ));
                }
                self.parse_function_def(true, is_async)
            }
            Some(Token::Async) => {
                self.advance();
                if self.current_token() != Some(&Token::Fn) {
                    return Err(format!(
                        "Expected 'fn' after 'async' at line {}, col {}",
                        span.line, span.col
                    ));
                }
                self.parse_function_def(false, true)
            }
            Some(Token::Fn) => self.parse_function_def(false, false),
            Some(Token::Return) => self.parse_return_statement(),
            Some(Token::Identifier(_)) => {
                if self.peek_token(1) == Some(&Token::Assign) {
                    self.parse_assignment()
                } else {
                    Ok(Statement::ExpressionStatement(self.parse_expression()?))
                }
            }
            other => Err(format!(
                "Unexpected token {:?} at line {}, col {}",
                other, span.line, span.col
            )),
        }
    }

    fn parse_import(&mut self) -> Result<Statement, String> {
        let span = self.current_span();
        self.advance(); // consume import / use
        let mut target = String::new();
        match self.current_token() {
            Some(Token::StringLiteral(s)) => {
                target = s.clone();
                self.advance();
            }
            Some(Token::Identifier(id)) => {
                target.push_str(id);
                self.advance();
                while matches!(self.current_token(), Some(Token::Slash) | Some(Token::Dot)) {
                    target.push('/');
                    self.advance();
                    if let Some(Token::Identifier(part)) = self.current_token() {
                        target.push_str(part);
                        self.advance();
                    } else if self.current_token() == Some(&Token::Power) {
                        target.push_str("power");
                        self.advance();
                    } else {
                        return Err(format!(
                            "Expected module/component name in import at line {}, col {}",
                            self.current_span().line,
                            self.current_span().col
                        ));
                    }
                }
            }
            _ => {
                return Err(format!(
                    "Expected component or module name after import at line {}, col {}",
                    span.line, span.col
                ));
            }
        }
        Ok(Statement::Import { target, span })
    }

    fn parse_cap_list(&mut self) -> Result<Vec<String>, String> {
        let mut caps = Vec::new();
        if self.current_token() != Some(&Token::OpenBracket) {
            return Ok(caps);
        }
        self.advance(); // consume '['
        if self.current_token() != Some(&Token::CloseBracket) {
            loop {
                match self.current_token() {
                    Some(Token::Identifier(cap)) => {
                        caps.push(cap.clone());
                        self.advance();
                    }
                    Some(Token::Power) => {
                        caps.push("power".to_string());
                        self.advance();
                    }
                    _ => {
                        return Err(format!(
                            "Expected capability name at line {}, col {}",
                            self.current_span().line,
                            self.current_span().col
                        ));
                    }
                }
                if self.current_token() == Some(&Token::Comma) {
                    self.advance();
                } else {
                    break;
                }
            }
        }
        self.expect(&Token::CloseBracket, "']'")?;
        Ok(caps)
    }

    fn parse_component_decl(&mut self) -> Result<Statement, String> {
        let span = self.current_span();
        self.advance(); // consume 'component'
        let name = match self.current_token() {
            Some(Token::Identifier(n)) => n.clone(),
            _ => {
                return Err(format!(
                    "Expected component name at line {}, col {}",
                    self.current_span().line,
                    self.current_span().col
                ));
            }
        };
        self.advance();
        let mut capabilities = self.parse_cap_list()?;
        let mut denied = Vec::new();
        let raw_body = self.parse_block()?;
        let end_line = self.previous_span().line;

        let mut body = Vec::new();
        for stmt in raw_body {
            match stmt {
                Statement::AllowCap { cap, .. } => {
                    if !capabilities.contains(&cap) {
                        capabilities.push(cap);
                    }
                }
                Statement::DenyCap { cap, .. } => {
                    if !denied.contains(&cap) {
                        denied.push(cap);
                    }
                }
                other => body.push(other),
            }
        }

        Ok(Statement::ComponentDecl {
            name,
            capabilities,
            denied,
            body,
            span,
            end_line,
        })
    }

    fn parse_app_decl(&mut self) -> Result<Statement, String> {
        let span = self.current_span();
        self.advance(); // consume 'app'
        let name = match self.current_token() {
            Some(Token::Identifier(n)) => n.clone(),
            _ => {
                return Err(format!(
                    "Expected app name at line {}, col {}",
                    self.current_span().line,
                    self.current_span().col
                ));
            }
        };
        self.advance();
        let mut capabilities = self.parse_cap_list()?;
        let mut denied = Vec::new();
        let raw_body = self.parse_block()?;
        let mut routes = Vec::new();
        let mut body = Vec::new();
        for stmt in raw_body {
            match stmt {
                Statement::Route(r) => routes.push(r),
                Statement::AllowCap { cap, .. } => {
                    if !capabilities.contains(&cap) {
                        capabilities.push(cap);
                    }
                }
                Statement::DenyCap { cap, .. } => {
                    if !denied.contains(&cap) {
                        denied.push(cap);
                    }
                }
                other => body.push(other),
            }
        }
        Ok(Statement::AppDecl {
            name,
            routes,
            capabilities,
            denied,
            body,
            span,
        })
    }

    fn parse_allow_cap(&mut self) -> Result<Statement, String> {
        let span = self.current_span();
        self.advance();
        let cap = match self.current_token() {
            Some(Token::Identifier(c)) => c.clone(),
            Some(Token::Power) => "power".to_string(),
            _ => {
                return Err(format!(
                    "Expected capability name after 'allow' at line {}, col {}",
                    span.line, span.col
                ));
            }
        };
        self.advance();
        Ok(Statement::AllowCap { cap, span })
    }

    fn parse_deny_cap(&mut self) -> Result<Statement, String> {
        let span = self.current_span();
        self.advance();
        let cap = match self.current_token() {
            Some(Token::Identifier(c)) => c.clone(),
            Some(Token::Power) => "power".to_string(),
            _ => {
                return Err(format!(
                    "Expected capability name after 'deny' at line {}, col {}",
                    span.line, span.col
                ));
            }
        };
        self.advance();
        Ok(Statement::DenyCap { cap, span })
    }

    fn parse_route_decl(&mut self) -> Result<RouteDecl, String> {
        let span = self.current_span();
        self.advance(); // consume 'route'
        let method = match self.current_token() {
            Some(Token::Identifier(m)) => m.to_uppercase(),
            Some(Token::StringLiteral(m)) => m.to_uppercase(),
            _ => {
                return Err(format!(
                    "Expected HTTP method (GET, POST, etc.) after 'route' at line {}, col {}",
                    span.line, span.col
                ));
            }
        };
        self.advance();
        let path = match self.current_token() {
            Some(Token::StringLiteral(p)) => p.clone(),
            _ => {
                return Err(format!(
                    "Expected route path string at line {}, col {}",
                    self.current_span().line,
                    self.current_span().col
                ));
            }
        };
        self.advance();
        self.expect(&Token::FatArrow, "'=>'")?;

        let first = match self.current_token() {
            Some(Token::Identifier(id)) => id.clone(),
            _ => {
                return Err(format!(
                    "Expected route handler name at line {}, col {}",
                    self.current_span().line,
                    self.current_span().col
                ));
            }
        };
        self.advance();

        let (target_component, target_fn) = if self.current_token() == Some(&Token::Dot) {
            self.advance();
            let method_name = match self.current_token() {
                Some(Token::Identifier(m)) => m.clone(),
                _ => {
                    return Err(format!(
                        "Expected function name after '.' in route handler at line {}, col {}",
                        self.current_span().line,
                        self.current_span().col
                    ));
                }
            };
            self.advance();
            (Some(first), method_name)
        } else {
            (None, first)
        };

        Ok(RouteDecl {
            method,
            path,
            target_component,
            target_fn,
            span,
        })
    }

    fn parse_power_config(&mut self) -> Result<Statement, String> {
        let span = self.current_span();
        self.advance(); // consume 'power'
        let entries = self.parse_config_block()?;
        Ok(Statement::PowerConfig { entries, span })
    }

    fn parse_rule_decl(&mut self) -> Result<Statement, String> {
        let span = self.current_span();
        self.advance(); // consume 'rule'
        let name = match self.current_token() {
            Some(Token::Identifier(n)) => n.clone(),
            _ => {
                return Err(format!(
                    "Expected rule name at line {}, col {}",
                    self.current_span().line,
                    self.current_span().col
                ));
            }
        };
        self.advance();
        let entries = self.parse_config_block()?;
        Ok(Statement::RuleDecl {
            name,
            entries,
            span,
        })
    }

    fn parse_config_block(&mut self) -> Result<Vec<ConfigEntry>, String> {
        self.expect(&Token::OpenBrace, "'{'")?;
        let mut entries = Vec::new();
        while let Some(tok) = self.current_token() {
            if *tok == Token::CloseBrace {
                self.advance();
                return Ok(entries);
            }
            if *tok == Token::EOF {
                break;
            }
            let key = match self.current_token() {
                Some(Token::Identifier(k)) => k.clone(),
                Some(Token::Power) => "power".to_string(),
                _ => {
                    return Err(format!(
                        "Expected config key at line {}, col {}, found {:?}",
                        self.current_span().line,
                        self.current_span().col,
                        self.current_token()
                    ));
                }
            };
            self.advance();
            if matches!(self.current_token(), Some(Token::Assign) | Some(Token::Colon)) {
                self.advance();
            } else {
                return Err(format!(
                    "Expected '=' or ':' after config key '{}' at line {}, col {}",
                    key,
                    self.current_span().line,
                    self.current_span().col
                ));
            }
            let value = match self.current_token() {
                Some(Token::StringLiteral(s)) => {
                    let v = ConfigValue::String(s.clone());
                    self.advance();
                    v
                }
                Some(Token::Number(n)) => {
                    let v = ConfigValue::Number(*n);
                    self.advance();
                    v
                }
                Some(Token::True) => {
                    self.advance();
                    ConfigValue::Bool(true)
                }
                Some(Token::False) => {
                    self.advance();
                    ConfigValue::Bool(false)
                }
                Some(Token::OpenBracket) => {
                    self.advance();
                    let mut items = Vec::new();
                    while self.current_token() != Some(&Token::CloseBracket) {
                        match self.current_token() {
                            Some(Token::StringLiteral(s)) => {
                                items.push(s.clone());
                                self.advance();
                            }
                            Some(Token::Identifier(id)) => {
                                items.push(id.clone());
                                self.advance();
                            }
                            _ => {
                                return Err(format!(
                                    "Expected string or identifier in config list at line {}, col {}",
                                    self.current_span().line,
                                    self.current_span().col
                                ));
                            }
                        }
                        if self.current_token() == Some(&Token::Comma) {
                            self.advance();
                        } else {
                            break;
                        }
                    }
                    self.expect(&Token::CloseBracket, "']'")?;
                    ConfigValue::List(items)
                }
                Some(Token::Identifier(s)) => {
                    let v = ConfigValue::String(s.clone());
                    self.advance();
                    v
                }
                _ => {
                    return Err(format!(
                        "Expected config value for '{}' at line {}, col {}",
                        key,
                        self.current_span().line,
                        self.current_span().col
                    ));
                }
            };
            entries.push(ConfigEntry { key, value });
            if matches!(
                self.current_token(),
                Some(Token::Comma) | Some(Token::Semicolon)
            ) {
                self.advance();
            }
        }
        Err("Expected '}' before end of file in config block".to_string())
    }

    fn parse_type_annotation(&mut self) -> Result<TypeAnnotation, String> {
        let span = self.current_span();
        match self.current_token() {
            Some(Token::Identifier(t)) => {
                let ty = match t.as_str() {
                    "num" | "f64" | "int" | "float" => TypeAnnotation::Num,
                    "str" | "string" => TypeAnnotation::Str,
                    "bool" => TypeAnnotation::Bool,
                    "array" | "tensor" => TypeAnnotation::Array,
                    "void" => TypeAnnotation::Void,
                    other => {
                        return Err(format!(
                            "Unknown type annotation '{}' at line {}, col {}",
                            other, span.line, span.col
                        ));
                    }
                };
                self.advance();
                Ok(ty)
            }
            _ => Err(format!(
                "Expected type annotation at line {}, col {}",
                span.line, span.col
            )),
        }
    }

    fn parse_function_def(&mut self, is_pub: bool, is_async: bool) -> Result<Statement, String> {
        let span = self.current_span();
        self.advance(); // consume 'fn'
        let name = match self.current_token() {
            Some(Token::Identifier(n)) => n.clone(),
            _ => {
                return Err(format!(
                    "Expected function name at line {}, col {}",
                    self.current_span().line,
                    self.current_span().col
                ));
            }
        };
        self.advance();
        self.expect(&Token::OpenParen, "'('")?;

        let mut params = Vec::new();
        if self.current_token() != Some(&Token::CloseParen) {
            loop {
                let arg_name = if let Some(Token::Identifier(n)) = self.current_token() {
                    let s = n.clone();
                    self.advance();
                    s
                } else {
                    return Err(format!(
                        "Expected argument name at line {}, col {}",
                        self.current_span().line,
                        self.current_span().col
                    ));
                };
                let ty = if self.current_token() == Some(&Token::Colon) {
                    self.advance();
                    Some(self.parse_type_annotation()?)
                } else {
                    None
                };
                params.push(Param { name: arg_name, ty });
                if self.current_token() == Some(&Token::Comma) {
                    self.advance();
                } else {
                    break;
                }
            }
        }
        self.expect(&Token::CloseParen, "')'")?;

        let return_type = if self.current_token() == Some(&Token::Colon) {
            self.advance();
            Some(self.parse_type_annotation()?)
        } else {
            None
        };

        let body = if self.current_token() == Some(&Token::FatArrow) {
            self.advance();
            vec![Statement::Return(Some(self.parse_expression()?))]
        } else {
            self.parse_block()?
        };

        Ok(Statement::FunctionDef {
            is_pub,
            is_async,
            name,
            params,
            return_type,
            body,
            span,
        })
    }

    fn parse_return_statement(&mut self) -> Result<Statement, String> {
        self.advance();
        if matches!(
            self.current_token(),
            Some(Token::CloseBrace) | Some(Token::Semicolon) | Some(Token::EOF) | None
        ) {
            return Ok(Statement::Return(None));
        }
        Ok(Statement::Return(Some(self.parse_expression()?)))
    }

    fn parse_if_statement(&mut self) -> Result<Statement, String> {
        self.advance();
        let condition = self.parse_expression()?;
        let then_branch = self.parse_block()?;
        let else_branch = if self.current_token() == Some(&Token::Else) {
            self.advance();
            if self.current_token() == Some(&Token::If) {
                Some(vec![self.parse_if_statement()?])
            } else {
                Some(self.parse_block()?)
            }
        } else {
            None
        };
        Ok(Statement::If {
            condition,
            then_branch,
            else_branch,
        })
    }

    fn parse_while_statement(&mut self) -> Result<Statement, String> {
        self.advance();
        let condition = self.parse_expression()?;
        let body = self.parse_block()?;
        Ok(Statement::While { condition, body })
    }

    fn parse_for_statement(&mut self) -> Result<Statement, String> {
        self.advance();
        let var = match self.current_token() {
            Some(Token::Identifier(n)) => n.clone(),
            _ => {
                return Err(format!(
                    "Expected loop variable name after 'for' at line {}, col {}",
                    self.current_span().line,
                    self.current_span().col
                ));
            }
        };
        self.advance();
        self.expect(&Token::In, "'in'")?;
        let iterable = self.parse_expression()?;
        let body = self.parse_block()?;
        Ok(Statement::For {
            var,
            iterable,
            body,
        })
    }

    fn parse_block(&mut self) -> Result<Vec<Statement>, String> {
        self.expect(&Token::OpenBrace, "'{'")?;
        let mut stmts = Vec::new();
        while self.current_token().is_some() {
            self.eat_optional_semicolons();
            let Some(tok) = self.current_token() else {
                break;
            };
            if *tok == Token::CloseBrace {
                self.advance();
                return Ok(stmts);
            }
            if *tok == Token::EOF {
                break;
            }
            stmts.push(self.parse_statement()?);
            self.eat_optional_semicolons();
        }
        Err("Expected '}' before end of file".to_string())
    }

    fn parse_print_statement(&mut self) -> Result<Statement, String> {
        self.advance();
        Ok(Statement::Print(self.parse_expression()?))
    }

    fn parse_let_statement(&mut self, is_const: bool) -> Result<Statement, String> {
        self.advance();
        let mut is_mutable = false;
        if !is_const && self.current_token() == Some(&Token::Mut) {
            is_mutable = true;
            self.advance();
        }
        let name = match self.current_token() {
            Some(Token::Identifier(n)) => n.clone(),
            _ => {
                return Err(format!(
                    "Expected identifier at line {}, col {}",
                    self.current_span().line,
                    self.current_span().col
                ));
            }
        };
        self.advance();
        let ty = if self.current_token() == Some(&Token::Colon) {
            self.advance();
            Some(self.parse_type_annotation()?)
        } else {
            None
        };
        self.expect(&Token::Assign, "'='")?;
        Ok(Statement::LetDeclaration {
            is_mutable,
            is_const,
            name,
            ty,
            value: self.parse_expression()?,
        })
    }

    fn parse_assignment(&mut self) -> Result<Statement, String> {
        let name = match self.current_token() {
            Some(Token::Identifier(n)) => n.clone(),
            _ => return Err("Expected identifier".into()),
        };
        self.advance();
        self.expect(&Token::Assign, "'='")?;
        Ok(Statement::Assignment {
            name,
            value: self.parse_expression()?,
        })
    }

    fn parse_expression(&mut self) -> Result<Expression, String> {
        self.parse_or()
    }

    fn parse_or(&mut self) -> Result<Expression, String> {
        let mut left = self.parse_and()?;
        while self.current_token() == Some(&Token::OrOr) {
            self.advance();
            let right = self.parse_and()?;
            left = Expression::BinaryOp(Box::new(left), Operator::Or, Box::new(right));
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> Result<Expression, String> {
        let mut left = self.parse_comparison()?;
        while self.current_token() == Some(&Token::AndAnd) {
            self.advance();
            let right = self.parse_comparison()?;
            left = Expression::BinaryOp(Box::new(left), Operator::And, Box::new(right));
        }
        Ok(left)
    }

    fn parse_comparison(&mut self) -> Result<Expression, String> {
        let mut left = self.parse_math()?;
        while let Some(tok) = self.current_token() {
            let op = match tok {
                Token::EqualEqual => Operator::Equal,
                Token::NotEqual => Operator::NotEqual,
                Token::LessThan => Operator::LessThan,
                Token::LessEqual => Operator::LessEqual,
                Token::GreaterThan => Operator::GreaterThan,
                Token::GreaterEqual => Operator::GreaterEqual,
                _ => break,
            };
            self.advance();
            left = Expression::BinaryOp(Box::new(left), op, Box::new(self.parse_math()?));
        }
        Ok(left)
    }

    fn parse_math(&mut self) -> Result<Expression, String> {
        let mut left = self.parse_term()?;
        while let Some(tok) = self.current_token() {
            let op = match tok {
                Token::Plus => Operator::Add,
                Token::Minus => Operator::Subtract,
                _ => break,
            };
            self.advance();
            left = Expression::BinaryOp(Box::new(left), op, Box::new(self.parse_term()?));
        }
        Ok(left)
    }

    fn parse_term(&mut self) -> Result<Expression, String> {
        let mut left = self.parse_unary()?;
        while let Some(tok) = self.current_token() {
            let op = match tok {
                Token::Asterisk => Operator::Multiply,
                Token::Slash => Operator::Divide,
                Token::Percent => Operator::Modulo,
                _ => break,
            };
            self.advance();
            left = Expression::BinaryOp(Box::new(left), op, Box::new(self.parse_unary()?));
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expression, String> {
        match self.current_token() {
            Some(Token::Minus) => {
                self.advance();
                Ok(Expression::Unary(
                    UnaryOp::Negate,
                    Box::new(self.parse_unary()?),
                ))
            }
            Some(Token::Bang) => {
                self.advance();
                Ok(Expression::Unary(
                    UnaryOp::Not,
                    Box::new(self.parse_unary()?),
                ))
            }
            _ => self.parse_postfix(),
        }
    }

    fn parse_postfix(&mut self) -> Result<Expression, String> {
        let mut expr = self.parse_primary()?;
        while self.current_token() == Some(&Token::OpenBracket) {
            self.advance();
            let index = self.parse_expression()?;
            self.expect(&Token::CloseBracket, "']'")?;
            expr = Expression::Index(Box::new(expr), Box::new(index));
        }
        Ok(expr)
    }

    fn parse_arg_list(&mut self) -> Result<Vec<Expression>, String> {
        self.advance(); // consume '('
        let mut args = Vec::new();
        if self.current_token() != Some(&Token::CloseParen) {
            loop {
                args.push(self.parse_expression()?);
                if self.current_token() == Some(&Token::Comma) {
                    self.advance();
                } else {
                    break;
                }
            }
        }
        self.expect(&Token::CloseParen, "')'")?;
        Ok(args)
    }

    fn parse_primary(&mut self) -> Result<Expression, String> {
        match self.current_token() {
            Some(Token::Number(n)) => {
                let val = *n;
                self.advance();
                Ok(Expression::Number(val))
            }
            Some(Token::True) => {
                self.advance();
                Ok(Expression::Bool(true))
            }
            Some(Token::False) => {
                self.advance();
                Ok(Expression::Bool(false))
            }
            Some(Token::StringLiteral(s)) => {
                let val = s.clone();
                self.advance();
                Ok(Expression::StringLiteral(val))
            }
            Some(Token::OpenParen) => {
                self.advance();
                let expr = self.parse_expression()?;
                self.expect(&Token::CloseParen, "')'")?;
                Ok(expr)
            }
            Some(Token::OpenBracket) => {
                self.advance();
                let mut elements = Vec::new();
                if self.current_token() != Some(&Token::CloseBracket) {
                    loop {
                        elements.push(self.parse_expression()?);
                        if self.current_token() == Some(&Token::Comma) {
                            self.advance();
                        } else {
                            break;
                        }
                    }
                }
                self.expect(&Token::CloseBracket, "']'")?;
                Ok(Expression::Array(elements))
            }
            Some(Token::Identifier(n)) => {
                let name = n.clone();
                self.advance();
                if self.current_token() == Some(&Token::OpenParen) {
                    let args = self.parse_arg_list()?;
                    Ok(Expression::Call(name, args))
                } else if self.current_token() == Some(&Token::Dot) {
                    self.advance();
                    let method = match self.current_token() {
                        Some(Token::Identifier(m)) => m.clone(),
                        _ => {
                            return Err(format!(
                                "Expected method name after '.' at line {}, col {}",
                                self.current_span().line,
                                self.current_span().col
                            ));
                        }
                    };
                    self.advance();
                    let args = if self.current_token() == Some(&Token::OpenParen) {
                        self.parse_arg_list()?
                    } else {
                        Vec::new()
                    };
                    Ok(Expression::MemberCall {
                        object: name,
                        method,
                        args,
                    })
                } else {
                    Ok(Expression::Identifier(name))
                }
            }
            other => Err(format!(
                "Expected a number, bool, string, array, or identifier at line {}, col {}, found {:?}",
                self.current_span().line,
                self.current_span().col,
                other
            )),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::compiler::lexer::tokenize;

    #[test]
    fn rejects_unclosed_block() {
        let tokens = tokenize("fn foo() { let x = 1").unwrap();
        let err = Parser::new(tokens).parse().unwrap_err();
        assert!(err.contains("Expected '}'"));
    }

    #[test]
    fn rejects_missing_assign_in_let() {
        let tokens = tokenize("let x 1").unwrap();
        let err = Parser::new(tokens).parse().unwrap_err();
        assert!(err.contains("Expected '='"));
    }

    #[test]
    fn parses_component_app_route_and_power() {
        let src = r#"
component Health [net] {
    pub fn check(): str {
        return "ok"
    }
}
power {
    mode = "eco"
    idle_sleep_ms = 50
}
app Server {
    route GET "/health" => Health.check
    pub fn start() {
        serve(8080)
    }
}
"#;
        let tokens = tokenize(src).unwrap();
        let ast = Parser::new(tokens).parse().unwrap();
        assert_eq!(ast.len(), 3);
        assert!(matches!(ast[0], Statement::ComponentDecl { .. }));
        assert!(matches!(ast[1], Statement::PowerConfig { .. }));
        assert!(matches!(ast[2], Statement::AppDecl { .. }));
    }
}
