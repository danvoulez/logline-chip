use crate::ast::{BinaryOp, Expression, UnaryOp};
use serde_json::Value as Json;
use thiserror::Error;

#[derive(Debug, Error)]
pub enum DslError {
    #[error("unexpected end of input")]
    Eof,
    #[error("unexpected token: {0}")]
    Unexpected(String),
    #[error("expected {expected}, got {got}")]
    Expected { expected: String, got: String },
    #[error("lexer error: {0}")]
    Lexer(String),
}

#[derive(Debug, Clone, PartialEq)]
enum Tok {
    Ident(String),
    Str(String),
    Num(f64),
    Bool(bool),
    Null,
    Dot,
    LParen,
    RParen,
    Op(String),
    And,
    Or,
    Not,
}

fn is_ident_start(c: char) -> bool {
    c.is_ascii_alphabetic() || c == '_'
}

fn is_ident_cont(c: char) -> bool {
    c.is_ascii_alphanumeric() || c == '_'
}

fn lex(mut s: &str) -> Result<Vec<Tok>, DslError> {
    let mut out = Vec::new();
    while !s.is_empty() {
        // skip ws
        let trimmed = s.trim_start();
        let ws = s.len() - trimmed.len();
        s = &s[ws..];
        if s.is_empty() {
            break;
        }

        let ch = s.chars().next().unwrap();
        match ch {
            '.' => {
                out.push(Tok::Dot);
                s = &s[1..];
            }
            '(' => {
                out.push(Tok::LParen);
                s = &s[1..];
            }
            ')' => {
                out.push(Tok::RParen);
                s = &s[1..];
            }
            '"' => {
                // string literal
                let mut i = 1;
                let mut buf = String::new();
                let chars: Vec<char> = s.chars().collect();
                while i < chars.len() {
                    let c = chars[i];
                    if c == '"' {
                        i += 1;
                        break;
                    }
                    if c == '\\' {
                        i += 1;
                        if i >= chars.len() {
                            return Err(DslError::Lexer("unterminated escape".into()));
                        }
                        let e = chars[i];
                        buf.push(match e {
                            'n' => '\n',
                            't' => '\t',
                            'r' => '\r',
                            '\\' => '\\',
                            '"' => '"',
                            other => other,
                        });
                        i += 1;
                        continue;
                    }
                    buf.push(c);
                    i += 1;
                }
                if i > chars.len() {
                    return Err(DslError::Lexer("unterminated string".into()));
                }
                out.push(Tok::Str(buf));
                s = &s[i..];
            }
            c if c.is_ascii_digit() || c == '-' => {
                // number
                let mut i = 0;
                let bytes = s.as_bytes();
                while i < bytes.len() {
                    let b = bytes[i] as char;
                    if b.is_ascii_digit() || b == '-' || b == '.' {
                        i += 1;
                    } else {
                        break;
                    }
                }
                let num_str = &s[..i];
                let n = num_str
                    .parse::<f64>()
                    .map_err(|e| DslError::Lexer(format!("bad number {num_str}: {e}")))?;
                out.push(Tok::Num(n));
                s = &s[i..];
            }
            c if is_ident_start(c) => {
                let mut i = 0;
                let chars: Vec<char> = s.chars().collect();
                while i < chars.len() && is_ident_cont(chars[i]) {
                    i += 1;
                }
                let word = &s[..s
                    .char_indices()
                    .nth(i)
                    .map(|(idx, _)| idx)
                    .unwrap_or(s.len())];
                let upper = word.to_ascii_uppercase();
                let tok = match upper.as_str() {
                    "AND" => Tok::And,
                    "OR" => Tok::Or,
                    "NOT" => Tok::Not,
                    "TRUE" => Tok::Bool(true),
                    "FALSE" => Tok::Bool(false),
                    "NULL" => Tok::Null,
                    _ => Tok::Ident(word.to_string()),
                };
                out.push(tok);
                s = &s[word.len()..];
            }
            '=' | '!' | '>' | '<' | '&' | '|' => {
                let two = if s.len() >= 2 { &s[..2] } else { s };
                let op = match two {
                    "==" | "!=" | ">=" | "<=" | "&&" | "||" => {
                        s = &s[2..];
                        two.to_string()
                    }
                    _ => {
                        s = &s[1..];
                        ch.to_string()
                    }
                };
                out.push(Tok::Op(op));
            }
            _ => {
                return Err(DslError::Lexer(format!("unexpected char: {ch}")));
            }
        }
    }
    Ok(out)
}

struct Parser {
    toks: Vec<Tok>,
    pos: usize,
}

impl Parser {
    fn new(toks: Vec<Tok>) -> Self {
        Self { toks, pos: 0 }
    }

    fn peek(&self) -> Option<&Tok> {
        self.toks.get(self.pos)
    }

    fn next(&mut self) -> Option<Tok> {
        let t = self.toks.get(self.pos).cloned();
        if t.is_some() {
            self.pos += 1;
        }
        t
    }

    #[allow(dead_code)]
    fn expect(&mut self, want: &str) -> Result<Tok, DslError> {
        self.next().ok_or(DslError::Eof).and_then(|t| {
            let got = format!("{t:?}");
            if got == want {
                Ok(t)
            } else {
                Err(DslError::Expected {
                    expected: want.into(),
                    got,
                })
            }
        })
    }

    fn parse_expr(&mut self) -> Result<Expression, DslError> {
        self.parse_or()
    }

    fn parse_or(&mut self) -> Result<Expression, DslError> {
        let mut left = self.parse_and()?;
        loop {
            match self.peek() {
                Some(Tok::Or) => {
                    self.next();
                    let right = self.parse_and()?;
                    left = Expression::Binary {
                        operator: BinaryOp::Or,
                        left: Box::new(left),
                        right: Box::new(right),
                    };
                }
                Some(Tok::Op(s)) if s == "||" => {
                    self.next();
                    let right = self.parse_and()?;
                    left = Expression::Binary {
                        operator: BinaryOp::Or,
                        left: Box::new(left),
                        right: Box::new(right),
                    };
                }
                _ => break,
            }
        }
        Ok(left)
    }

    fn parse_and(&mut self) -> Result<Expression, DslError> {
        let mut left = self.parse_unary()?;
        loop {
            match self.peek() {
                Some(Tok::And) => {
                    self.next();
                    let right = self.parse_unary()?;
                    left = Expression::Binary {
                        operator: BinaryOp::And,
                        left: Box::new(left),
                        right: Box::new(right),
                    };
                }
                Some(Tok::Op(s)) if s == "&&" => {
                    self.next();
                    let right = self.parse_unary()?;
                    left = Expression::Binary {
                        operator: BinaryOp::And,
                        left: Box::new(left),
                        right: Box::new(right),
                    };
                }
                _ => break,
            }
        }
        Ok(left)
    }

    fn parse_unary(&mut self) -> Result<Expression, DslError> {
        match self.peek() {
            Some(Tok::Not) => {
                self.next();
                let arg = self.parse_unary()?;
                Ok(Expression::Unary {
                    operator: UnaryOp::Not,
                    argument: Box::new(arg),
                })
            }
            Some(Tok::Op(s)) if s == "!" => {
                self.next();
                let arg = self.parse_unary()?;
                Ok(Expression::Unary {
                    operator: UnaryOp::Not,
                    argument: Box::new(arg),
                })
            }
            _ => self.parse_primary(),
        }
    }

    fn parse_primary(&mut self) -> Result<Expression, DslError> {
        match self.peek() {
            Some(Tok::LParen) => {
                self.next();
                let e = self.parse_expr()?;
                match self.next() {
                    Some(Tok::RParen) => Ok(e),
                    other => Err(DslError::Expected {
                        expected: "RParen".into(),
                        got: format!("{other:?}"),
                    }),
                }
            }
            _ => self.parse_comparison(),
        }
    }

    fn parse_comparison(&mut self) -> Result<Expression, DslError> {
        let left = self.parse_term()?;
        match self.peek() {
            Some(Tok::Op(op)) if ["==", "=", "!=", ">", "<", ">=", "<="].contains(&op.as_str()) => {
                let op = match self.next().unwrap() {
                    Tok::Op(s) => s,
                    _ => unreachable!(),
                };
                let right = self.parse_term()?;
                let bop = match op.as_str() {
                    "==" | "=" => BinaryOp::Eq,
                    "!=" => BinaryOp::Neq,
                    ">" => BinaryOp::Gt,
                    "<" => BinaryOp::Lt,
                    ">=" => BinaryOp::Gte,
                    "<=" => BinaryOp::Lte,
                    _ => return Err(DslError::Unexpected(op)),
                };
                Ok(Expression::Binary {
                    operator: bop,
                    left: Box::new(left),
                    right: Box::new(right),
                })
            }
            _ => Ok(left),
        }
    }

    fn parse_term(&mut self) -> Result<Expression, DslError> {
        match self.next().ok_or(DslError::Eof)? {
            Tok::Ident(id) if id == "ctx" => {
                // ctx.<a>.<b>...
                let mut path: Vec<String> = Vec::new();
                while let Some(Tok::Dot) = self.peek() {
                    self.next();
                    match self.next() {
                        Some(Tok::Ident(seg)) => path.push(seg),
                        other => {
                            return Err(DslError::Expected {
                                expected: "Ident".into(),
                                got: format!("{other:?}"),
                            })
                        }
                    }
                }
                Ok(Expression::ContextRef {
                    path,
                    fallback: None,
                })
            }
            Tok::Ident(other) => Err(DslError::Unexpected(format!(
                "unexpected identifier `{other}` (did you mean ctx.<path>?)"
            ))),
            Tok::Str(s) => Ok(Expression::Literal {
                value: Json::String(s),
            }),
            Tok::Num(n) => Ok(Expression::Literal {
                value: Json::Number(serde_json::Number::from_f64(n).unwrap()),
            }),
            Tok::Bool(b) => Ok(Expression::Literal {
                value: Json::Bool(b),
            }),
            Tok::Null => Ok(Expression::Literal { value: Json::Null }),
            t => Err(DslError::Unexpected(format!("{t:?}"))),
        }
    }
}

pub fn parse_dsl(source: &str) -> Result<Expression, DslError> {
    let toks = lex(source)?;
    let mut p = Parser::new(toks);
    let expr = p.parse_expr()?;
    if p.peek().is_some() {
        return Err(DslError::Unexpected(format!(
            "trailing token: {:?}",
            p.peek()
        )));
    }
    Ok(expr)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parses_simple_compare() {
        let e = parse_dsl("ctx.user.kind == \"premium\"").unwrap();
        match e {
            Expression::Binary { .. } => {}
            _ => panic!("expected binary"),
        }
    }

    #[test]
    fn parses_and_or() {
        let e = parse_dsl("ctx.a == 1 AND ctx.b == 2").unwrap();
        match e {
            Expression::Binary {
                operator: BinaryOp::And,
                ..
            } => {}
            _ => panic!("expected and"),
        }
    }
}
