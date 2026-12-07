//! Recursive-descent parser for the swcirc design language.

use alloc::format;
use alloc::string::String;
use alloc::vec::Vec;

use crate::ast::{Arity, Edge, Expr, Op, Program, Statement};
use crate::error::{Error, Result};
use crate::lexer::{tokenize, Token, TokenKind};

/// Parse a complete design description.
pub fn parse(source: &str) -> Result<Program> {
    let tokens = tokenize(source)?;
    let lines: Vec<&str> = source.lines().collect();
    let mut parser = Parser {
        tokens,
        position: 0,
        lines,
    };
    parser.program()
}

struct Parser<'src> {
    tokens: Vec<Token>,
    position: usize,
    lines: Vec<&'src str>,
}

impl Parser<'_> {
    fn program(&mut self) -> Result<Program> {
        let mut program = Program::default();
        loop {
            let token = self.peek().clone();
            match token.kind {
                TokenKind::Eof => break,
                TokenKind::Ident if token.text == "port" => {
                    self.advance();
                    self.expect(TokenKind::Colon, "expected ':' after 'port'")?;
                    let mut names = Vec::new();
                    loop {
                        let name = self.expect_ident("expected a port name")?;
                        names.push(name);
                        if self.peek().kind == TokenKind::Comma {
                            self.advance();
                        } else {
                            break;
                        }
                    }
                    self.expect(TokenKind::Semi, "expected ';' after port list")?;
                    program.ports.extend(names);
                }
                TokenKind::Ident if token.text == "clock" => {
                    self.advance();
                    self.expect(TokenKind::Colon, "expected ':' after 'clock'")?;
                    let name = self.expect_ident("expected a clock name")?;
                    self.expect(TokenKind::Semi, "expected ';' after clock declaration")?;
                    if program.clock.is_some() {
                        return Err(self.error_here("clock declared more than once", &token));
                    }
                    program.clock = Some(name);
                }
                TokenKind::Ident if token.text == "next" => {
                    self.advance();
                    self.expect(TokenKind::Lt, "expected '<' after 'next'")?;
                    let trigger_token = self.expect(TokenKind::Ident, "expected a trigger type")?;
                    let trigger = match trigger_token.text.as_str() {
                        "rising" => Edge::Rising,
                        "falling" => Edge::Falling,
                        _ => {
                            return Err(self.error_at(
                                &trigger_token,
                                "unknown register trigger; expected rising or falling (the old names up, down, up_flat and down_flat were removed)",
                            ));
                        }
                    };
                    self.expect(TokenKind::Gt, "expected '>' after trigger type")?;
                    self.expect(TokenKind::LParen, "expected '(' after 'next<...>'")?;
                    let name = self.expect_ident("expected a state output name")?;
                    self.expect(TokenKind::RParen, "expected ')' after state output name")?;
                    self.expect(TokenKind::Eq, "expected '=' after next-state target")?;
                    let expr = self.expression()?;
                    self.expect(TokenKind::Semi, "expected ';' after next-state equation")?;
                    program.statements.push(Statement::StateUpdate {
                        trigger,
                        name,
                        expr,
                    });
                }
                TokenKind::Ident if token.text == "latch" => {
                    self.advance();
                    self.expect(TokenKind::Lt, "expected '<' after 'latch'")?;
                    let phase_token = self.expect(TokenKind::Ident, "expected a latch phase")?;
                    let trigger = match phase_token.text.as_str() {
                        "high" => Edge::High,
                        "low" => Edge::Low,
                        _ => {
                            return Err(self.error_at(
                                &phase_token,
                                "unknown latch phase; expected high or low",
                            ));
                        }
                    };
                    self.expect(TokenKind::Gt, "expected '>' after latch phase")?;
                    self.expect(TokenKind::LParen, "expected '(' after 'latch<...>'")?;
                    let name = self.expect_ident("expected a state output name")?;
                    self.expect(TokenKind::RParen, "expected ')' after state output name")?;
                    self.expect(TokenKind::Eq, "expected '=' after next-state target")?;
                    let expr = self.expression()?;
                    self.expect(TokenKind::Semi, "expected ';' after next-state equation")?;
                    program.statements.push(Statement::StateUpdate {
                        trigger,
                        name,
                        expr,
                    });
                }
                TokenKind::Ident if token.text == "assume" => {
                    self.advance();
                    self.expect(TokenKind::Colon, "expected ':' after 'assume'")?;
                    let expr = self.expression()?;
                    self.expect(TokenKind::Semi, "expected ';' after assume constraint")?;
                    program.assumes.push(expr);
                }
                TokenKind::Ident if token.text == "assert" => {
                    self.advance();
                    self.expect(TokenKind::Colon, "expected ':' after 'assert'")?;
                    let expr = self.expression()?;
                    self.expect(TokenKind::Semi, "expected ';' after assert constraint")?;
                    program.asserts.push(expr);
                }
                TokenKind::Ident if token.text == "forbidden" => {
                    self.advance();
                    self.expect(TokenKind::Colon, "expected ':' after 'forbidden'")?;
                    let expr = self.expression()?;
                    self.expect(TokenKind::Semi, "expected ';' after forbidden constraint")?;
                    program.assumes.push(Expr::Call(Op::Not, alloc::vec![expr]));
                }
                TokenKind::Ident => {
                    let name = token.text.clone();
                    self.advance();
                    self.expect(TokenKind::Eq, "expected '=' in assignment")?;
                    let expr = self.expression()?;
                    self.expect(TokenKind::Semi, "expected ';' after assignment")?;
                    program.statements.push(Statement::Assign { name, expr });
                }
                _ => return Err(self.error_here("expected a declaration or assignment", &token)),
            }
        }
        // A `port:` statement is mandatory because it declares the interface.
        if program.ports.is_empty() {
            let token = self.tokens.last().cloned().unwrap_or(Token {
                kind: TokenKind::Eof,
                text: String::new(),
                line: 1,
                column: 1,
            });
            return Err(self.error_at(&token, "missing 'port:' declaration"));
        }
        Ok(program)
    }

    fn expression(&mut self) -> Result<Expr> {
        self.or_expression()
    }

    fn or_expression(&mut self) -> Result<Expr> {
        let mut left = self.xor_expression()?;
        while self.peek().kind == TokenKind::Pipe {
            self.advance();
            let right = self.xor_expression()?;
            left = Expr::Call(Op::Or, alloc::vec![left, right]);
        }
        Ok(left)
    }

    fn xor_expression(&mut self) -> Result<Expr> {
        let mut left = self.and_expression()?;
        while self.peek().kind == TokenKind::Caret {
            self.advance();
            let right = self.and_expression()?;
            left = Expr::Call(Op::Xor, alloc::vec![left, right]);
        }
        Ok(left)
    }

    fn and_expression(&mut self) -> Result<Expr> {
        let mut left = self.unary_expression()?;
        while self.peek().kind == TokenKind::Amp {
            self.advance();
            let right = self.unary_expression()?;
            left = Expr::Call(Op::And, alloc::vec![left, right]);
        }
        Ok(left)
    }

    fn unary_expression(&mut self) -> Result<Expr> {
        if self.peek().kind == TokenKind::Bang {
            self.advance();
            let inner = self.unary_expression()?;
            return Ok(Expr::Call(Op::Not, alloc::vec![inner]));
        }
        self.primary_expression()
    }

    fn primary_expression(&mut self) -> Result<Expr> {
        let token = self.peek().clone();
        match token.kind {
            TokenKind::Bool => {
                self.advance();
                Ok(Expr::Const(token.text == "1"))
            }
            TokenKind::LParen => {
                self.advance();
                let inner = self.expression()?;
                self.expect(TokenKind::RParen, "expected ')'")?;
                Ok(inner)
            }
            TokenKind::Ident => {
                if self.peek_ahead(1).kind == TokenKind::LParen {
                    self.advance();
                    let op = Op::from_name(&token.text).ok_or_else(|| {
                        self.error_at(
                            &token,
                            &format!(
                                "unknown function '{}'; expected not, and, or, nand, nor, xor, xnor, mux, buf, onehot or onehot0",
                                token.text
                            ),
                        )
                    })?;
                    self.advance();
                    let mut args = Vec::new();
                    if self.peek().kind != TokenKind::RParen {
                        loop {
                            args.push(self.expression()?);
                            if self.peek().kind == TokenKind::Comma {
                                self.advance();
                            } else {
                                break;
                            }
                        }
                    }
                    self.expect(TokenKind::RParen, "expected ')' after arguments")?;
                    self.check_arity(op, args.len(), &token)?;
                    Ok(Expr::Call(op, args))
                } else {
                    self.advance();
                    Ok(Expr::Var(token.text))
                }
            }
            _ => Err(self.error_here("expected an expression", &token)),
        }
    }

    fn check_arity(&self, op: Op, count: usize, token: &Token) -> Result<()> {
        let ok = match op.arity() {
            Arity::Exact(want) => count == want,
            Arity::AtLeast(min) => count >= min,
        };
        if ok {
            return Ok(());
        }
        let expected = match op.arity() {
            Arity::Exact(want) => format!("exactly {want}"),
            Arity::AtLeast(min) => format!("at least {min}"),
        };
        Err(self.error_at(
            token,
            &format!(
                "'{}' expects {expected} argument(s), got {count}",
                op.name()
            ),
        ))
    }

    fn peek(&self) -> &Token {
        &self.tokens[self.position.min(self.tokens.len() - 1)]
    }

    fn peek_ahead(&self, offset: usize) -> &Token {
        let index = (self.position + offset).min(self.tokens.len() - 1);
        &self.tokens[index]
    }

    fn advance(&mut self) {
        if self.position < self.tokens.len() - 1 {
            self.position += 1;
        }
    }

    fn expect(&mut self, kind: TokenKind, message: &str) -> Result<Token> {
        let token = self.peek().clone();
        if token.kind == kind {
            self.advance();
            Ok(token)
        } else {
            Err(self.error_at(&token, message))
        }
    }

    fn expect_ident(&mut self, message: &str) -> Result<String> {
        let token = self.expect(TokenKind::Ident, message)?;
        Ok(token.text)
    }

    fn error_here(&self, message: &str, token: &Token) -> Error {
        self.error_at(token, message)
    }

    fn error_at(&self, token: &Token, message: &str) -> Error {
        Error::parse(message, token.line, token.column, self.snippet(token.line))
    }

    fn snippet(&self, line: u32) -> Option<String> {
        self.lines
            .get((line as usize).saturating_sub(1))
            .map(|text| String::from(*text))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::ast::Edge;

    #[test]
    fn parses_not_gate() {
        let program = parse("port: X, Y;\nY = not(X);\n").unwrap();
        assert_eq!(program.ports, alloc::vec!["X", "Y"]);
        assert_eq!(program.statements.len(), 1);
        match &program.statements[0] {
            Statement::Assign { name, expr } => {
                assert_eq!(name, "Y");
                assert_eq!(
                    *expr,
                    Expr::Call(Op::Not, alloc::vec![Expr::Var(String::from("X"))])
                );
            }
            other => panic!("unexpected statement {other:?}"),
        }
    }

    #[test]
    fn parses_infix_and_precedence() {
        let program = parse("port: A, B, C, Y;\nY = A | B & C;\n").unwrap();
        match &program.statements[0] {
            Statement::Assign { expr, .. } => {
                // | binds looser than &, so this is A | (B & C).
                assert_eq!(
                    *expr,
                    Expr::Call(
                        Op::Or,
                        alloc::vec![
                            Expr::Var(String::from("A")),
                            Expr::Call(
                                Op::And,
                                alloc::vec![
                                    Expr::Var(String::from("B")),
                                    Expr::Var(String::from("C"))
                                ]
                            )
                        ]
                    )
                );
            }
            other => panic!("unexpected statement {other:?}"),
        }
    }

    #[test]
    fn parses_sequential() {
        let program = parse("port: T, Q;\nnext<rising>(Q) = xor(T, Q);\n").unwrap();
        match &program.statements[0] {
            Statement::StateUpdate { trigger, name, .. } => {
                assert_eq!(*trigger, Edge::Rising);
                assert_eq!(name, "Q");
            }
            other => panic!("unexpected statement {other:?}"),
        }
    }

    #[test]
    fn parses_operator_aliases() {
        let program = parse("port: A, B, C, D, Y;\nY = ~A * B + C && D;\n").unwrap();
        match &program.statements[0] {
            Statement::Assign { expr, .. } => {
                // `+` and `*` mean OR/AND; `~` means NOT; precedence is
                // unary > AND > XOR > OR.
                assert_eq!(
                    *expr,
                    Expr::Call(
                        Op::Or,
                        alloc::vec![
                            Expr::Call(
                                Op::And,
                                alloc::vec![
                                    Expr::Call(Op::Not, alloc::vec![Expr::Var(String::from("A"))]),
                                    Expr::Var(String::from("B"))
                                ]
                            ),
                            Expr::Call(
                                Op::And,
                                alloc::vec![
                                    Expr::Var(String::from("C")),
                                    Expr::Var(String::from("D"))
                                ]
                            )
                        ]
                    )
                );
            }
            other => panic!("unexpected statement {other:?}"),
        }
    }

    #[test]
    fn parentheses_override_precedence() {
        let program = parse("port: A, B, C, Y;\nY = (A | B) & C;\n").unwrap();
        match &program.statements[0] {
            Statement::Assign { expr, .. } => {
                assert_eq!(
                    *expr,
                    Expr::Call(
                        Op::And,
                        alloc::vec![
                            Expr::Call(
                                Op::Or,
                                alloc::vec![
                                    Expr::Var(String::from("A")),
                                    Expr::Var(String::from("B"))
                                ]
                            ),
                            Expr::Var(String::from("C"))
                        ]
                    )
                );
            }
            other => panic!("unexpected statement {other:?}"),
        }
    }

    #[test]
    fn infix_and_function_forms_mix() {
        let program = parse("port: A, B, C, Y;\nY = not(A & B) | (C ^ ~A);\n").unwrap();
        match &program.statements[0] {
            Statement::Assign { expr, .. } => match expr {
                Expr::Call(Op::Or, args) => {
                    assert_eq!(args.len(), 2);
                    assert!(matches!(args[0], Expr::Call(Op::Not, _)));
                    assert!(matches!(args[1], Expr::Call(Op::Xor, _)));
                }
                other => panic!("unexpected expression {other:?}"),
            },
            other => panic!("unexpected statement {other:?}"),
        }
    }

    #[test]
    fn doubled_boolean_operators() {
        let program = parse("port: A, B, C, Y;\nY = A && B || C;\n").unwrap();
        match &program.statements[0] {
            Statement::Assign { expr, .. } => match expr {
                Expr::Call(Op::Or, args) => {
                    assert!(matches!(args[0], Expr::Call(Op::And, _)));
                }
                other => panic!("unexpected expression {other:?}"),
            },
            other => panic!("unexpected statement {other:?}"),
        }
    }

    #[test]
    fn parses_operator_sequential_expression() {
        let program =
            parse("port: CLK, E, D, Q;\nnext<rising>(Q) = (~E & Q) | (E & D);\n").unwrap();
        match &program.statements[0] {
            Statement::StateUpdate { trigger, name, .. } => {
                assert_eq!(*trigger, Edge::Rising);
                assert_eq!(name, "Q");
            }
            other => panic!("unexpected statement {other:?}"),
        }
    }

    #[test]
    fn parses_latch_phases() {
        let program = parse("port: D, Q;\nlatch<high>(Q) = D;\n").unwrap();
        match &program.statements[0] {
            Statement::StateUpdate { trigger, name, .. } => {
                assert_eq!(*trigger, Edge::High);
                assert_eq!(name, "Q");
            }
            other => panic!("unexpected statement {other:?}"),
        }
        let program = parse("port: D, Q;\nlatch<low>(Q) = D;\n").unwrap();
        match &program.statements[0] {
            Statement::StateUpdate { trigger, .. } => assert_eq!(*trigger, Edge::Low),
            other => panic!("unexpected statement {other:?}"),
        }
    }

    #[test]
    fn rejects_old_trigger_names() {
        for source in [
            "port: T, Q;\nnext<up>(Q) = T;\n",
            "port: T, Q;\nnext<down>(Q) = T;\n",
            "port: T, Q;\nnext<up_flat>(Q) = T;\n",
            "port: T, Q;\nnext<down_flat>(Q) = T;\n",
        ] {
            let error = parse(source).unwrap_err();
            assert!(
                error.message.contains("unknown register trigger"),
                "{}",
                error.message
            );
        }
        assert!(parse("port: D, Q;\nlatch<rising>(Q) = D;\n")
            .unwrap_err()
            .message
            .contains("unknown latch phase"));
    }

    #[test]
    fn parses_constraints() {
        let program =
            parse("port: S, R, Q, QN;\nassume: ~(S & R);\nassert: Q ^ QN;\nforbidden: S & R;\n")
                .unwrap();
        assert_eq!(program.assumes.len(), 2);
        assert_eq!(program.asserts.len(), 1);
        // `forbidden: X` is sugar for `assume: ~X`.
        assert!(matches!(
            program.assumes[1],
            Expr::Call(Op::Not, ref args) if matches!(args[0], Expr::Call(Op::And, _))
        ));
    }

    #[test]
    fn parses_onehot_functions() {
        let program = parse("port: A, B, Y;\nY = onehot(A, B);\n").unwrap();
        match &program.statements[0] {
            Statement::Assign { expr, .. } => {
                assert!(matches!(expr, Expr::Call(Op::OneHot, args) if args.len() == 2));
            }
            other => panic!("unexpected statement {other:?}"),
        }
        let program = parse("port: A, B, Y;\nY = onehot0(A, B);\n").unwrap();
        match &program.statements[0] {
            Statement::Assign { expr, .. } => {
                assert!(matches!(expr, Expr::Call(Op::OneHot0, args) if args.len() == 2));
            }
            other => panic!("unexpected statement {other:?}"),
        }
    }

    #[test]
    fn rejects_unknown_function() {
        let error = parse("port: X, Y;\nY = annd(X, X);\n").unwrap_err();
        assert!(error.message.contains("unknown function"));
        assert_eq!(error.line, Some(2));
    }

    #[test]
    fn rejects_bad_arity() {
        let error = parse("port: X, Y;\nY = not(X, X);\n").unwrap_err();
        assert!(error.message.contains("expects exactly 1"));
    }

    #[test]
    fn missing_ports_is_an_error() {
        let error = parse("Y = not(X);\n").unwrap_err();
        assert!(error.message.contains("port"));
    }
}
