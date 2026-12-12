use super::lex;
use crate::token::{FStringToken, TokenKind};

fn kinds(src: &str) -> Vec<TokenKind> {
    lex(src)
        .expect("lex should succeed")
        .into_iter()
        .map(|t| t.kind)
        .collect()
}

#[test]
fn set_minus_backslash() {
    assert_eq!(
        kinds("s \\ {3}"),
        vec![
            TokenKind::Ident("s".into()),
            TokenKind::SetMinus,
            TokenKind::LBrace,
            TokenKind::Integer("3".into()),
            TokenKind::RBrace,
            TokenKind::Eof,
        ]
    );
}

#[test]
fn string_prefixes() {
    // Ordinary `"..."`, single-quoted string `'...'`, raw `r"..."`/`r'...'` (no escapes).
    assert_eq!(
        kinds(r#""a\nb""#),
        vec![
            TokenKind::Str {
                value: "a\nb".into(),
                raw: false,
                single: false
            },
            TokenKind::Eof
        ]
    );
    assert_eq!(
        kinds(r#"'hello'"#),
        vec![
            TokenKind::Str {
                value: "hello".into(),
                raw: false,
                single: true
            },
            TokenKind::Eof
        ]
    );
    assert_eq!(
        kinds(r#"r"a\nb""#),
        vec![
            TokenKind::Str {
                value: "a\\nb".into(),
                raw: true,
                single: false
            },
            TokenKind::Eof
        ]
    );
    assert_eq!(
        kinds(r#"r'a\nb'"#),
        vec![
            TokenKind::Str {
                value: "a\\nb".into(),
                raw: true,
                single: true
            },
            TokenKind::Eof
        ]
    );
}

#[test]
fn single_quote_char_vs_string() {
    // A single character is a `Char`, a longer (or empty) literal is a string (spec appendix A).
    assert_eq!(kinds("'a'"), vec![TokenKind::Char('a'), TokenKind::Eof]);
    assert_eq!(
        kinds("'ab'"),
        vec![
            TokenKind::Str {
                value: "ab".into(),
                raw: false,
                single: true
            },
            TokenKind::Eof
        ]
    );
    assert_eq!(
        kinds("''"),
        vec![
            TokenKind::Str {
                value: String::new(),
                raw: false,
                single: true
            },
            TokenKind::Eof
        ]
    );
    assert_eq!(kinds("'\\n'"), vec![TokenKind::Char('\n'), TokenKind::Eof]);
}

#[test]
fn fstrings_split_parts() {
    let toks = lex(r#"f"a{x} b""#).unwrap();
    match &toks[0].kind {
        TokenKind::FStr(parts) => {
            assert_eq!(parts.len(), 3);
            assert_eq!(parts[0], FStringToken::Lit("a".into()));
            let TokenKind::FStr(_) = toks[0].kind else {
                unreachable!()
            };
            match &parts[1] {
                FStringToken::Interp { expr, spec } => {
                    assert_eq!(spec, &None);
                    let kinds: Vec<_> = expr.iter().map(|t| &t.kind).collect();
                    assert_eq!(kinds, vec![&TokenKind::Ident("x".into()), &TokenKind::Eof]);
                }
                _ => panic!("expected interpolation"),
            }
            assert_eq!(parts[2], FStringToken::Lit(" b".into()));
        }
        _ => panic!("expected FStr token"),
    }
}

#[test]
fn fstring_escapes_and_braces() {
    let toks = lex(r#"f"{{x}} = {1 + 2}""#).unwrap();
    match &toks[0].kind {
        TokenKind::FStr(parts) => {
            assert_eq!(parts[0], FStringToken::Lit("{x} = ".into()));
            match &parts[1] {
                FStringToken::Interp { expr, spec } => {
                    assert_eq!(spec, &None);
                    let kinds: Vec<_> = expr.iter().map(|t| &t.kind).collect();
                    assert_eq!(
                        kinds,
                        vec![
                            &TokenKind::Integer("1".into()),
                            &TokenKind::Plus,
                            &TokenKind::Integer("2".into()),
                            &TokenKind::Eof
                        ]
                    );
                }
                _ => panic!("expected interpolation"),
            }
        }
        _ => panic!("expected FStr token"),
    }
}

#[test]
fn fstring_spec_and_raw() {
    let toks = lex(r#"f"{pi:0.2}""#).unwrap();
    match &toks[0].kind {
        TokenKind::FStr(parts) => match &parts[0] {
            FStringToken::Interp { expr, spec } => {
                assert_eq!(spec.as_deref(), Some("0.2"));
                let kinds: Vec<_> = expr.iter().map(|t| &t.kind).collect();
                assert_eq!(kinds, vec![&TokenKind::Ident("pi".into()), &TokenKind::Eof]);
            }
            _ => panic!("expected interpolation"),
        },
        _ => panic!("expected FStr token"),
    }
    // Raw f-string keeps literal backslashes outside interpolations.
    let toks = lex(r#"rf"a\nb{x}""#).unwrap();
    match &toks[0].kind {
        TokenKind::FStr(parts) => {
            assert_eq!(parts[0], FStringToken::Lit("a\\nb".into()));
        }
        _ => panic!("expected FStr token"),
    }
}

#[test]
fn fstring_nested_is_error() {
    let err = lex(r#"f"a { f"b" } c""#).unwrap_err();
    assert!(
        err[0].message.contains("nested f-string"),
        "message = {}",
        err[0].message
    );
}

#[test]
fn fstring_unterminated_is_error() {
    assert!(lex(r#"f"a {x"#).is_err());
    assert!(lex(r#"f"unterminated"#).is_err());
}

#[test]
fn backslash_symbol_still_works() {
    assert_eq!(
        kinds("\\pi"),
        vec![TokenKind::Symbol("pi".into()), TokenKind::Eof]
    );
}

#[test]
fn union_and_intersect() {
    assert_eq!(
        kinds("a ∪ b ∩ c"),
        vec![
            TokenKind::Ident("a".into()),
            TokenKind::Union,
            TokenKind::Ident("b".into()),
            TokenKind::Intersect,
            TokenKind::Ident("c".into()),
            TokenKind::Eof,
        ]
    );
}

#[test]
fn backslash_before_operator_is_set_minus() {
    assert_eq!(
        kinds("s \\ ∩ {1}"),
        vec![
            TokenKind::Ident("s".into()),
            TokenKind::SetMinus,
            TokenKind::Intersect,
            TokenKind::LBrace,
            TokenKind::Integer("1".into()),
            TokenKind::RBrace,
            TokenKind::Eof,
        ]
    );
}
