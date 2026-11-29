//! Stage 1 checks: the lexer. Read-only: `learn check` refreshes this file.

mod common;

use waves::lexer::{Keyword, Lexer, Mode, Token};

fn tokens(src: &str) -> Vec<Token<'_>> {
    Lexer::new(src).collect()
}

/// Every token with the line `line()` reports right after it.
fn with_lines(src: &str) -> Vec<(usize, Token<'_>)> {
    let mut lexer = Lexer::new(src);
    let mut out = Vec::new();
    while let Some(token) = lexer.next() {
        out.push((lexer.line(), token));
    }
    out
}

const ALL: [(Keyword, &str); 13] = [
    (Keyword::Comment, "$comment"),
    (Keyword::Date, "$date"),
    (Keyword::Version, "$version"),
    (Keyword::Timescale, "$timescale"),
    (Keyword::Scope, "$scope"),
    (Keyword::Upscope, "$upscope"),
    (Keyword::Var, "$var"),
    (Keyword::EndDefinitions, "$enddefinitions"),
    (Keyword::DumpVars, "$dumpvars"),
    (Keyword::DumpAll, "$dumpall"),
    (Keyword::DumpOn, "$dumpon"),
    (Keyword::DumpOff, "$dumpoff"),
    (Keyword::End, "$end"),
];

#[test]
fn keywords_round_trip() {
    for (keyword, word) in ALL {
        assert_eq!(keyword.as_str(), word, "as_str of {keyword:?}");
        assert_eq!(
            Keyword::from_word(word),
            Some(keyword),
            "from_word({word:?})"
        );
    }
    for word in ["$foo", "var", "$END", "$", ""] {
        assert_eq!(Keyword::from_word(word), None, "from_word({word:?})");
    }
}

const EXAMPLE: &str = "\
$timescale 1ns $end
$scope module top $end
$var wire 1 # clk $end
$var reg 4 $ q [3:0] $end
$upscope $end
$enddefinitions $end
$comment #5 is not a time $end
#0
$dumpvars
0#
bxx01 $
$end
#5
1#
";

#[test]
fn header_tokens() {
    use Keyword as K;
    use Token as T;
    let expected = vec![
        (1, T::Keyword(K::Timescale)),
        (1, T::Word("1ns")),
        (1, T::Keyword(K::End)),
        (2, T::Keyword(K::Scope)),
        (2, T::Word("module")),
        (2, T::Word("top")),
        (2, T::Keyword(K::End)),
        (3, T::Keyword(K::Var)),
        (3, T::Word("wire")),
        (3, T::Word("1")),
        (3, T::Word("#")),
        (3, T::Word("clk")),
        (3, T::Keyword(K::End)),
        (4, T::Keyword(K::Var)),
        (4, T::Word("reg")),
        (4, T::Word("4")),
        (4, T::Word("$")),
        (4, T::Word("q")),
        (4, T::Word("[3:0]")),
        (4, T::Keyword(K::End)),
        (5, T::Keyword(K::Upscope)),
        (5, T::Keyword(K::End)),
        (6, T::Keyword(K::EndDefinitions)),
        (6, T::Keyword(K::End)),
        (7, T::Keyword(K::Comment)),
        (7, T::Text("#5 is not a time")),
        (7, T::Keyword(K::End)),
        (8, T::Time(0)),
        (9, T::Keyword(K::DumpVars)),
        (
            10,
            T::Scalar {
                value: '0',
                id: "#",
            },
        ),
        (
            11,
            T::Vector {
                bits: "xx01",
                id: "$",
            },
        ),
        (12, T::Keyword(K::End)),
        (13, T::Time(5)),
        (
            14,
            T::Scalar {
                value: '1',
                id: "#",
            },
        ),
    ];
    let got = with_lines(EXAMPLE);
    for (i, (want, got)) in expected.iter().zip(&got).enumerate() {
        assert_eq!(got, want, "token {}", i + 1);
    }
    assert_eq!(got.len(), expected.len(), "number of tokens");
}

#[test]
fn ids_that_look_like_tokens() {
    for id in ["$", "#", "#5", "0!", "$end2", "b1", "r0"] {
        let src = format!("$var wire 1 {id} sig $end");
        let got = tokens(&src);
        assert_eq!(got[3], Token::Word(id), "the id code in {src:?}");
        assert_eq!(got[5], Token::Keyword(Keyword::End), "the $end of {src:?}");
    }
}

#[test]
fn body_tokens() {
    let src = "#0\n$dumpvars\n0!\n1\"\nx#\nX$\nz%\nZ&\nb1010 '\nB1x (\nr0.5 )\nR-2e3 *\nb11\n+\nb ,\n$end\n";
    let expected = vec![
        Token::Time(0),
        Token::Keyword(Keyword::DumpVars),
        Token::Scalar {
            value: '0',
            id: "!",
        },
        Token::Scalar {
            value: '1',
            id: "\"",
        },
        Token::Scalar {
            value: 'x',
            id: "#",
        },
        Token::Scalar {
            value: 'X',
            id: "$",
        },
        Token::Scalar {
            value: 'z',
            id: "%",
        },
        Token::Scalar {
            value: 'Z',
            id: "&",
        },
        Token::Vector {
            bits: "1010",
            id: "'",
        },
        Token::Vector {
            bits: "1x",
            id: "(",
        },
        Token::Real {
            value: "0.5",
            id: ")",
        },
        Token::Real {
            value: "-2e3",
            id: "*",
        },
        Token::Vector {
            bits: "11",
            id: "+",
        },
        Token::Vector { bits: "", id: "," },
        Token::Keyword(Keyword::End),
    ];
    assert_eq!(tokens(src), expected);
}

#[test]
fn text_blocks() {
    use Keyword as K;
    assert_eq!(
        tokens("$comment see $enddefinitions below $end"),
        vec![
            Token::Keyword(K::Comment),
            Token::Text("see $enddefinitions below"),
            Token::Keyword(K::End)
        ]
    );
    assert_eq!(
        tokens("$date\n   Mon Nov 30\n   12:00:00 2026\n$end\n"),
        vec![
            Token::Keyword(K::Date),
            Token::Text("Mon Nov 30\n   12:00:00 2026"),
            Token::Keyword(K::End)
        ]
    );
    assert_eq!(
        tokens("$comment $end"),
        vec![Token::Keyword(K::Comment), Token::Keyword(K::End)]
    );
    assert_eq!(
        tokens("$comment #5 b1 ! $end #6"),
        vec![
            Token::Keyword(K::Comment),
            Token::Text("#5 b1 !"),
            Token::Keyword(K::End),
            Token::Time(6)
        ]
    );
    assert_eq!(
        tokens("$version tool$end 2 $end"),
        vec![
            Token::Keyword(K::Version),
            Token::Text("tool$end 2"),
            Token::Keyword(K::End)
        ],
        "`$end` inside a word doesn't end the text"
    );
}

#[test]
fn malformed_words() {
    let src = "# #x #+5 #99999999999999999999 1 2! hello b1010";
    let expected: Vec<Token> = src.split(' ').map(Token::Word).collect();
    assert_eq!(tokens(src), expected);
}

#[test]
fn line_numbers() {
    let lines: Vec<usize> = with_lines(EXAMPLE).iter().map(|(l, _)| *l).collect();
    let expected = [
        1, 1, 1, 2, 2, 2, 2, 3, 3, 3, 3, 3, 3, 4, 4, 4, 4, 4, 4, 4, 5, 5, 6, 6, 7, 7, 7, 8, 9, 10,
        11, 12, 13, 14,
    ];
    assert_eq!(lines, expected, "line() after each token of the example");

    let crlf: Vec<usize> = with_lines("#0\r\n1!\r\n#5\r\n0!\r\n")
        .iter()
        .map(|(l, _)| *l)
        .collect();
    assert_eq!(crlf, [1, 2, 3, 4], "a file with \\r\\n line ends");

    let comment = with_lines("$comment\nline a\nline b\n$end\n#7");
    let got: Vec<usize> = comment.iter().map(|(l, _)| *l).collect();
    assert_eq!(got, [1, 2, 4, 5], "$comment, its text, $end, #7");

    let mut lexer = Lexer::new("#1\n\n#2\n\n\n");
    while lexer.next().is_some() {}
    assert_eq!(
        lexer.line(),
        3,
        "line() after None is the last token's line"
    );
}

#[test]
fn resume() {
    let mut lexer = Lexer::resume("tail of it $end #5 1!", Mode::Text, 40);
    assert_eq!(lexer.mode(), Mode::Text);
    assert_eq!(lexer.next(), Some(Token::Text("tail of it")));
    assert_eq!(lexer.line(), 40);
    assert_eq!(lexer.next(), Some(Token::Keyword(Keyword::End)));
    assert_eq!(lexer.mode(), Mode::Top);
    assert_eq!(lexer.next(), Some(Token::Time(5)));
    assert_eq!(
        lexer.next(),
        Some(Token::Scalar {
            value: '1',
            id: "!"
        })
    );
    assert_eq!(lexer.next(), None);

    let mut lexer = Lexer::resume("$var wire 1", Mode::Top, 7);
    while lexer.next().is_some() {}
    assert_eq!(lexer.mode(), Mode::Words, "a line that ends inside $var");
    let mut lexer = Lexer::resume("a $end", Mode::Words, 8);
    assert_eq!(lexer.next(), Some(Token::Word("a")));
    assert_eq!(lexer.line(), 8);
    let mut lexer = Lexer::resume("$comment still", Mode::Top, 1);
    while lexer.next().is_some() {}
    assert_eq!(
        lexer.mode(),
        Mode::Text,
        "a line that ends inside a comment"
    );
}

#[test]
fn rest() {
    let mut lexer = Lexer::new("$enddefinitions $end #0 1!");
    assert_eq!(lexer.rest(), "$enddefinitions $end #0 1!");
    lexer.next();
    lexer.next();
    assert_eq!(lexer.rest(), " #0 1!");
    while lexer.next().is_some() {}
    assert_eq!(lexer.rest(), "");
}

fn inside(src: &str, part: &str) -> bool {
    part.is_empty() || src.as_bytes().as_ptr_range().contains(&part.as_ptr())
}

#[test]
fn zero_copy() {
    for name in [common::ICARUS, common::VERILATOR] {
        let src = common::fixture(name);
        for token in Lexer::new(&src) {
            let parts: Vec<&str> = match token {
                Token::UnknownKeyword(s) | Token::Text(s) | Token::Word(s) => vec![s],
                Token::Scalar { id, .. } => vec![id],
                Token::Vector { bits, id } => vec![bits, id],
                Token::Real { value, id } => vec![value, id],
                Token::Keyword(_) | Token::Time(_) => vec![],
            };
            for part in parts {
                assert!(
                    inside(&src, part),
                    "{name}: {part:?} in {token:?} is not a slice of the input"
                );
            }
        }
    }
}

/// Compiles only if tokens borrow the input, not the lexer that is dropped in here.
fn ids(src: &str) -> Vec<&str> {
    Lexer::new(src)
        .filter_map(|t| match t {
            Token::Scalar { id, .. } | Token::Vector { id, .. } => Some(id),
            _ => None,
        })
        .collect()
}

#[test]
fn tokens_outlive_the_lexer() {
    let src = String::from("#0 0! b10 \" #1 1!");
    assert_eq!(ids(&src), ["!", "\"", "!"]);
}

#[test]
fn fused() {
    for src in ["#0 1!", "$comment never closed", "$var wire 1 ! a", ""] {
        let mut lexer = Lexer::new(src);
        while lexer.next().is_some() {}
        for _ in 0..3 {
            assert_eq!(lexer.next(), None, "next() after None, on {src:?}");
        }
    }
}

#[test]
fn real_dumps() {
    // keyword, unknown keyword, text, word, time, scalar, vector, real
    let cases = [
        (common::ICARUS, [50, 0, 3, 66, 28, 30, 43, 2]),
        (common::VERILATOR, [42, 0, 1, 66, 28, 30, 32, 2]),
    ];
    for (name, expected) in cases {
        let src = common::fixture(name);
        let mut counts = [0; 8];
        let mut in_command = false;
        for token in Lexer::new(&src) {
            let kind = match token {
                Token::Keyword(k) => {
                    in_command = matches!(
                        k,
                        Keyword::Timescale
                            | Keyword::Scope
                            | Keyword::Upscope
                            | Keyword::Var
                            | Keyword::EndDefinitions
                    );
                    0
                }
                Token::UnknownKeyword(_) => 1,
                Token::Text(_) => 2,
                Token::Word(w) => {
                    assert!(in_command, "{name}: Word({w:?}) outside a command");
                    3
                }
                Token::Time(_) => 4,
                Token::Scalar { .. } => 5,
                Token::Vector { .. } => 6,
                Token::Real { .. } => 7,
            };
            counts[kind] += 1;
        }
        assert_eq!(
            counts, expected,
            "{name}: counts of keyword, unknown, text, word, time, scalar, vector, real"
        );
    }
}
