//! Type grammar (spec §4/§18.4).

use super::Parser;
use crate::ast::*;
use crate::error::SyntaxError;
use crate::token::{TokenKind, describe};

impl Parser {
    /// Type parsing (spec §4/§18.4). Recursion guard (spec §16.4): generic nesting
    /// (`Array<Array<…>>`, `Result<A, B>`, fn types) recurses through this function.
    pub(crate) fn parse_type(&mut self) -> Result<Type, SyntaxError> {
        self.enter_nest(self.span())?;
        let r = self.parse_type_inner();
        self.nest -= 1;
        r
    }

    fn parse_type_inner(&mut self) -> Result<Type, SyntaxError> {
        self.skip_newlines();
        let t = self.bump();
        match t.kind {
            TokenKind::KwSelfType => Ok(Type::SelfType),
            TokenKind::Ident(s) => match s.as_str() {
                "Number" => Ok(Type::Number),
                "Integer" => Ok(Type::Integer),
                "Rational" => Ok(Type::Rational),
                "F64" => Ok(Type::F64),
                "F32" => Ok(Type::F32),
                "I8" => Ok(Type::I8),
                "I16" => Ok(Type::I16),
                "I32" => Ok(Type::I32),
                "I64" => Ok(Type::I64),
                "I128" => Ok(Type::I128),
                "U8" => Ok(Type::U8),
                "U16" => Ok(Type::U16),
                "U32" => Ok(Type::U32),
                "U64" => Ok(Type::U64),
                "U128" => Ok(Type::U128),
                "Isize" => Ok(Type::Isize),
                "Usize" => Ok(Type::Usize),
                "Complex" => Ok(Type::Complex),
                "Expr" => Ok(Type::Expr),
                "Symbol" => Ok(Type::Symbol),
                "Bool" => Ok(Type::Bool),
                "String" => Ok(Type::String),
                "Char" => Ok(Type::Char),
                "Array" => {
                    self.expect(&TokenKind::Lt, "`<`")?;
                    let inner = self.parse_type()?;
                    self.expect(&TokenKind::Gt, "`>`")?;
                    Ok(Type::Array(Box::new(inner)))
                }
                "Matrix" => {
                    self.expect(&TokenKind::Lt, "`<`")?;
                    let inner = self.parse_type()?;
                    self.expect(&TokenKind::Gt, "`>`")?;
                    Ok(Type::Matrix(Box::new(inner)))
                }
                "Tuple" => {
                    self.expect(&TokenKind::Lt, "`<`")?;
                    let params = self.parse_type_list()?;
                    self.expect(&TokenKind::Gt, "`>`")?;
                    Ok(Type::Tuple(params))
                }
                "Option" => {
                    self.expect(&TokenKind::Lt, "`<`")?;
                    let inner = self.parse_type()?;
                    self.expect(&TokenKind::Gt, "`>`")?;
                    Ok(Type::Option(Box::new(inner)))
                }
                "Result" => {
                    self.expect(&TokenKind::Lt, "`<`")?;
                    let ok = self.parse_type()?;
                    self.skip_newlines();
                    self.expect(&TokenKind::Comma, "`,`")?;
                    self.skip_newlines();
                    let err = self.parse_type()?;
                    self.expect(&TokenKind::Gt, "`>`")?;
                    Ok(Type::Result(Box::new(ok), Box::new(err)))
                }
                "Fn" | "MFn" => {
                    let is_mfn = s == "MFn";
                    self.expect(&TokenKind::LParen, "`(`")?;
                    let params = self.parse_type_list()?;
                    self.expect(&TokenKind::RParen, "`)`")?;
                    self.expect(&TokenKind::Arrow, "`->`")?;
                    let ret = self.parse_type()?;
                    if is_mfn {
                        Ok(Type::MFn {
                            params,
                            ret: Box::new(ret),
                        })
                    } else {
                        Ok(Type::Fn {
                            params,
                            ret: Box::new(ret),
                        })
                    }
                }
                _ => {
                    let mut segs = vec![s];
                    while self.eat(&TokenKind::ColonColon).is_some() {
                        let seg = self.parse_module_segment()?;
                        segs.push(seg.value);
                    }
                    Ok(Type::User(Spanned {
                        value: segs.join("::"),
                        span: t.span,
                    }))
                }
            },
            _ => Err(self.err(
                t.span,
                format!("expected type, found {}", describe(&t.kind)),
            )),
        }
    }

    pub(crate) fn parse_type_list(&mut self) -> Result<Vec<Type>, SyntaxError> {
        let mut types = Vec::new();
        self.skip_newlines();
        if !self.at(&TokenKind::RParen) && !self.at(&TokenKind::Gt) {
            loop {
                types.push(self.parse_type()?);
                self.skip_newlines();
                if self.eat(&TokenKind::Comma).is_some() {
                    self.skip_newlines();
                    continue;
                }
                break;
            }
        }
        Ok(types)
    }
}
