use std::collections::VecDeque;

use anyhow::{Result, bail};
use logos::{Lexer, Logos};

use super::value::{LingoNode, parse_float};

#[derive(Logos, Debug, PartialEq)]
#[logos(skip r"[ \r\t\n\f]+")]
enum Tokenizer {
    // Numbers stay raw so a value can be read as int or float on demand.
    #[regex(r"-?[0-9]+(?:\.[0-9]+)?", |lex| lex.slice().to_string())]
    Number(String),
    #[regex(r#""([^"\\]|\\.)*""#, |lex| {
    let s = lex.slice();
    s[1..s.len()-1].to_string()
    })]
    String(String),
    #[regex(r"#[a-zA-Z_][a-zA-Z0-9_]*", |lex|{
    let s = lex.slice();
    s[1..s.len()].to_string()
    })]
    Key(String),
    #[token("(")]
    LParen,
    #[token(")")]
    RParen,
    #[token("[")]
    LBracket,
    #[token("]")]
    RBracket,
    #[token(",")]
    Comma,
    #[token(":")]
    Colon,
    // Bare words: keywords (color/rect/point/void) and keys Rained writes
    // without `#`, e.g. `colorTreatment:"standard"`.
    #[regex(r"[a-zA-Z_][a-zA-Z0-9_]*", |lex| lex.slice().to_string())]
    Ident(String),
}

struct Parser<'a> {
    lexer: Lexer<'a, Tokenizer>,
    buf: VecDeque<Tokenizer>,
}

impl<'a> Parser<'a> {
    fn new(lexer: Lexer<'a, Tokenizer>) -> Self {
        Self {
            lexer,
            buf: VecDeque::new(),
        }
    }

    /// Buffer until `n` tokens are available; running out of input is an error.
    fn fill(&mut self, n: usize) -> Result<()> {
        while self.buf.len() < n {
            let token = match self.lexer.next() {
                Some(Ok(token)) => token,
                Some(Err(())) => bail!("error while lexing"),
                None => bail!("unexpected end of input"),
            };
            self.buf.push_back(token);
        }
        Ok(())
    }

    fn get_token(&mut self) -> Result<Tokenizer> {
        self.fill(1)?;
        // `fill` returned `Ok`, so a token is buffered.
        Ok(self
            .buf
            .pop_front()
            .expect("fill buffers at least one token"))
    }

    fn peek_token(&mut self, n: usize) -> Result<&Tokenizer> {
        self.fill(n + 1)?;
        Ok(self.buf.get(n).expect("fill buffers n + 1 tokens"))
    }

    fn get_n_token<const N: usize>(&mut self) -> Result<[Tokenizer; N]> {
        self.fill(N)?;
        let tokens: Vec<Tokenizer> = (0..N)
            .map(|_| self.buf.pop_front().expect("fill buffers N tokens"))
            .collect();
        Ok(tokens.try_into().expect("collected exactly N tokens"))
    }

    fn parse_expr(&mut self) -> Result<LingoNode> {
        let token = self.get_token()?;
        match token {
            Tokenizer::Number(raw) => Ok(LingoNode::Number(raw)),
            Tokenizer::String(s) => Ok(LingoNode::String(s)),
            Tokenizer::LBracket => self.parse_list_or_dict(),
            Tokenizer::Ident(word) => match word.as_str() {
                "void" => Ok(LingoNode::Void),
                "color" => {
                    let [
                        Tokenizer::LParen,
                        Tokenizer::Number(r),
                        Tokenizer::Comma,
                        Tokenizer::Number(g),
                        Tokenizer::Comma,
                        Tokenizer::Number(b),
                        Tokenizer::RParen,
                    ] = self.get_n_token()?
                    else {
                        let span = self.lexer.span();
                        bail!(
                            "unexpected token at {}:{} while parsing `color(...)` parameters",
                            span.start,
                            span.end
                        );
                    };

                    let component = |raw: &str| -> Result<u8> {
                        let value = parse_float(raw)?;
                        // C# `(byte)` cast: 265 -> 9.
                        Ok((value.trunc() as i64 & 0xFF) as u8)
                    };

                    Ok(LingoNode::Color(
                        component(&r)?,
                        component(&g)?,
                        component(&b)?,
                    ))
                }
                "rect" => {
                    let [
                        Tokenizer::LParen,
                        Tokenizer::Number(a),
                        Tokenizer::Comma,
                        Tokenizer::Number(b),
                        Tokenizer::Comma,
                        Tokenizer::Number(c),
                        Tokenizer::Comma,
                        Tokenizer::Number(d),
                        Tokenizer::RParen,
                    ] = self.get_n_token()?
                    else {
                        let span = self.lexer.span();
                        bail!(
                            "unexpected token at {}:{} while parsing `rect(...)` parameters",
                            span.start,
                            span.end
                        );
                    };
                    Ok(LingoNode::Rect(a, b, c, d))
                }
                "point" => {
                    let [
                        Tokenizer::LParen,
                        Tokenizer::Number(x),
                        Tokenizer::Comma,
                        Tokenizer::Number(y),
                        Tokenizer::RParen,
                    ] = self.get_n_token()?
                    else {
                        let span = self.lexer.span();
                        bail!(
                            "unexpected token at {}:{} while parsing `point(...)` parameters",
                            span.start,
                            span.end
                        );
                    };
                    Ok(LingoNode::Point(x, y))
                }
                other => bail!("unexpected word `{other}`"),
            },
            other => {
                let span = self.lexer.span();
                bail!("unexpected token {other:?} at {}:{}", span.start, span.end)
            }
        }
    }

    fn parse_list_or_dict(&mut self) -> Result<LingoNode> {
        if self.peek_token(0)? == &Tokenizer::RBracket {
            self.get_token()?;
            return Ok(LingoNode::List(Vec::new()));
        }

        let is_dict = matches!(self.peek_token(0)?, Tokenizer::Key(_))
            || (matches!(self.peek_token(0)?, Tokenizer::Ident(_))
                && self.peek_token(1)? == &Tokenizer::Colon);

        if is_dict {
            let mut vec = Vec::new();
            loop {
                let (Tokenizer::Key(key) | Tokenizer::Ident(key), Tokenizer::Colon, value) =
                    (self.get_token()?, self.get_token()?, self.parse_expr()?)
                else {
                    let span = self.lexer.span();
                    bail!(
                        "unexpected token at {}:{} while parsing a dictionary entry",
                        span.start,
                        span.end
                    );
                };
                vec.push((key, value));
                match self.get_token()? {
                    Tokenizer::RBracket => break,
                    Tokenizer::Comma => continue,
                    other => bail!("expected `,` or `]` after a dictionary value, found {other:?}"),
                }
            }
            Ok(LingoNode::Dict(vec))
        } else {
            let mut vec = Vec::new();
            loop {
                let value = self.parse_expr()?;
                vec.push(value);
                match self.get_token()? {
                    Tokenizer::RBracket => break,
                    Tokenizer::Comma => continue,
                    other => bail!("expected `,` or `]` after a list value, found {other:?}"),
                }
            }
            Ok(LingoNode::List(vec))
        }
    }
}

pub fn parse_lingo(string: &str) -> Result<LingoNode> {
    let lexer = Tokenizer::lexer(string);
    let mut parser = Parser::new(lexer);
    parser.parse_expr()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geometry::{IVec2, Vec2};
    use crate::util::LingoRect;

    #[test]
    fn point_and_rect_have_int_and_float_views() {
        let node =
            parse_lingo("[point(1.9, -2.2), rect(1.5, 2.5, 3.5, 4.5)]").expect("lingo parses");
        let items = Vec::<LingoNode>::try_from(node).expect("list conversion");

        assert_eq!(
            IVec2::try_from(items[0].clone()).unwrap(),
            IVec2::new(1, -2)
        );
        let point = Vec2::try_from(items[0].clone()).unwrap();
        assert!((point.x - 1.9).abs() < 1e-6);
        assert!((point.y + 2.2).abs() < 1e-6);

        let rect = LingoRect::try_from(items[1].clone()).unwrap();
        assert!((rect.x - 1.5).abs() < 1e-6);
        assert!((rect.y - 2.5).abs() < 1e-6);
        assert!((rect.width - 3.5).abs() < 1e-6);
        assert!((rect.height - 4.5).abs() < 1e-6);
    }

    #[test]
    fn bare_keys_are_accepted() {
        let dict = parse_lingo(r#"[colorTreatment:"bevel", #tp:"standard"]"#)
            .and_then(Vec::<(String, LingoNode)>::try_from)
            .expect("bare key parses");
        assert_eq!(dict[0].0, "colorTreatment");
        assert_eq!(dict[1].0, "tp");
    }

    #[test]
    fn malformed_input_names_what_was_expected() {
        // Enough tokens to reach the shape check, but not a `color(r, g, b)`.
        let err = parse_lingo("color(1, 2, 3, 4)").unwrap_err();
        assert!(err.to_string().contains("color(...)"), "{err}");

        let err = parse_lingo("[1, 2").unwrap_err();
        assert!(err.to_string().contains("unexpected end of input"), "{err}");

        let err = parse_lingo("[1 2]").unwrap_err();
        assert!(err.to_string().contains("expected `,` or `]`"), "{err}");
    }
}
