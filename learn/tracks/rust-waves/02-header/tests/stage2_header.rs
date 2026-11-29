//! Stage 2 checks: the header and its errors. Read-only: `learn check` refreshes this file.

mod common;

use std::error::Error;

use waves::error::{ErrorKind, ParseError, report};
use waves::header::{
    Header, ScopeKind, TimeUnit, Timescale, TimescaleError, VarKind, parse_header,
};
use waves::lexer::{Keyword, Lexer, Token};

fn ts(magnitude: u32, unit: TimeUnit) -> Timescale {
    Timescale { magnitude, unit }
}

#[test]
fn timescale_from_str() {
    assert_eq!("1ps".parse(), Ok(ts(1, TimeUnit::Ps)));
    assert_eq!("10 ns".parse(), Ok(ts(10, TimeUnit::Ns)));
    assert_eq!(" 100fs ".parse(), Ok(ts(100, TimeUnit::Fs)));
    assert_eq!("1s".parse(), Ok(ts(1, TimeUnit::S)));
    assert_eq!(
        "2ns".parse::<Timescale>(),
        Err(TimescaleError::Magnitude("2".into()))
    );
    assert_eq!(
        "1 parsec".parse::<Timescale>(),
        Err(TimescaleError::Unit("parsec".into()))
    );
    assert_eq!("".parse::<Timescale>(), Err(TimescaleError::Empty));
    assert_eq!(
        "ns".parse::<Timescale>(),
        Err(TimescaleError::Magnitude("".into()))
    );
    for text in ["1s", "10ms", "100us", "1ns", "10ps", "100fs"] {
        assert_eq!(
            text.parse::<Timescale>().map(|t| t.to_string()),
            Ok(text.to_string())
        );
    }
    assert_eq!(TimescaleError::Empty.to_string(), "no time given");
    assert_eq!(
        TimescaleError::Magnitude("2".into()).to_string(),
        "magnitude must be 1, 10 or 100, found `2`"
    );
    assert_eq!(
        TimescaleError::Unit("parsec".into()).to_string(),
        "unknown time unit `parsec`"
    );
}

#[test]
fn time_units() {
    let units = [
        (TimeUnit::S, "s", 1_000_000_000_000_000),
        (TimeUnit::Ms, "ms", 1_000_000_000_000),
        (TimeUnit::Us, "us", 1_000_000_000),
        (TimeUnit::Ns, "ns", 1_000_000),
        (TimeUnit::Ps, "ps", 1_000),
        (TimeUnit::Fs, "fs", 1),
    ];
    for (unit, name, femtos) in units {
        assert_eq!(unit.as_str(), name);
        assert_eq!(unit.femtos(), femtos, "femtos of {name}");
    }
}

#[test]
fn kinds() {
    let vars = [
        "event",
        "integer",
        "parameter",
        "real",
        "realtime",
        "reg",
        "supply0",
        "supply1",
        "time",
        "tri",
        "triand",
        "trior",
        "trireg",
        "tri0",
        "tri1",
        "wand",
        "wire",
        "wor",
    ];
    for word in vars {
        let kind = VarKind::from_word(word);
        assert!(
            !matches!(kind, VarKind::Other(_)),
            "{word} is an IEEE var type"
        );
        assert_eq!(kind.name(), word);
        assert_eq!(
            kind.is_real(),
            word == "real" || word == "realtime",
            "is_real of {word}"
        );
    }
    assert_eq!(VarKind::from_word("wire"), VarKind::Wire);
    assert_eq!(VarKind::from_word("logic"), VarKind::Other("logic".into()));
    assert_eq!(VarKind::from_word("logic").name(), "logic");
    let scopes = [
        ("module", ScopeKind::Module),
        ("task", ScopeKind::Task),
        ("function", ScopeKind::Function),
        ("begin", ScopeKind::Begin),
        ("fork", ScopeKind::Fork),
    ];
    for (word, kind) in scopes {
        assert_eq!(ScopeKind::from_word(word), kind);
    }
    assert_eq!(
        ScopeKind::from_word("interface"),
        ScopeKind::Other("interface".into())
    );
}

#[test]
fn token_display() {
    let cases = [
        (Token::Keyword(Keyword::Var), "$var"),
        (Token::UnknownKeyword("$attrbegin"), "$attrbegin"),
        (Token::Text("a note"), "a note"),
        (Token::Word("wire"), "wire"),
        (Token::Time(5), "#5"),
        (
            Token::Scalar {
                value: '1',
                id: "!",
            },
            "1!",
        ),
        (
            Token::Vector {
                bits: "10",
                id: "$",
            },
            "b10 $",
        ),
        (
            Token::Real {
                value: "0.5",
                id: "(",
            },
            "r0.5 (",
        ),
    ];
    for (token, text) in cases {
        assert_eq!(token.to_string(), text);
    }
}

/// (path, width, kind, id, index) of every var.
fn vars(h: &Header) -> Vec<(String, u32, String, String, Option<String>)> {
    h.vars
        .iter()
        .map(|v| {
            (
                v.path.clone(),
                v.width,
                v.kind.name().to_string(),
                v.id.clone(),
                v.index.clone(),
            )
        })
        .collect()
}

fn var(
    path: &str,
    width: u32,
    kind: &str,
    id: &str,
    index: Option<&str>,
) -> (String, u32, String, String, Option<String>) {
    (
        path.into(),
        width,
        kind.into(),
        id.into(),
        index.map(String::from),
    )
}

#[test]
fn icarus_header() {
    let h = Header::parse(&common::fixture(common::ICARUS)).expect("the Icarus header parses");
    assert_eq!(h.date.as_deref(), Some("Sat Nov 28 17:06:59 2026"));
    assert_eq!(h.version.as_deref(), Some("Icarus Verilog"));
    assert_eq!(h.timescale, Some(ts(1, TimeUnit::Ps)));
    assert_eq!(
        h.comments,
        Vec::<String>::new(),
        "the $comment is in the body"
    );
    let expected = vec![
        var("tb.zbus", 4, "wire", "!", Some("[3:0]")),
        var("tb.wrap", 1, "wire", "\"", None),
        var("tb.nib", 4, "wire", "#", Some("[3:0]")),
        var("tb.count", 8, "wire", "$", Some("[7:0]")),
        var("tb.clk", 1, "reg", "%", None),
        var("tb.en", 1, "reg", "&", None),
        var("tb.rst_n", 1, "reg", "'", None),
        var("tb.cycles", 32, "integer", "(", Some("[31:0]")),
        var("tb.r", 1, "real", ")", None),
        var("tb.dut.clk", 1, "wire", "%", None),
        var("tb.dut.en", 1, "wire", "&", None),
        var("tb.dut.rst_n", 1, "wire", "'", None),
        var("tb.dut.wrap", 1, "wire", "\"", None),
        var("tb.dut.count", 8, "reg", "*", Some("[7:0]")),
    ];
    assert_eq!(vars(&h), expected);
    assert_eq!(h.scopes.len(), 1, "one top scope");
    let tb = &h.scopes[0];
    assert_eq!((&tb.kind, tb.name.as_str()), (&ScopeKind::Module, "tb"));
    assert_eq!(tb.vars, (0..9).collect::<Vec<_>>());
    assert_eq!(tb.scopes.len(), 1);
    let dut = &tb.scopes[0];
    assert_eq!(dut.name, "dut");
    assert_eq!(dut.vars, (9..14).collect::<Vec<_>>());
    assert!(dut.scopes.is_empty());
    assert_eq!(
        h.vars[4].id, h.vars[9].id,
        "tb.clk and tb.dut.clk are one net"
    );
    assert_eq!(h.vars[4].name, "clk");
}

#[test]
fn verilator_header() {
    let h =
        Header::parse(&common::fixture(common::VERILATOR)).expect("the Verilator header parses");
    assert_eq!(h.date, None);
    assert_eq!(h.version.as_deref(), Some("Generated by VerilatedVcd"));
    assert_eq!(h.timescale, Some(ts(1, TimeUnit::Ps)));
    let expected = vec![
        var("tb.clk", 1, "wire", "\"", None),
        var("tb.rst_n", 1, "wire", "#", None),
        var("tb.en", 1, "wire", "$", None),
        var("tb.count", 8, "wire", "%", Some("[7:0]")),
        var("tb.wrap", 1, "wire", "&", None),
        var("tb.nib", 4, "wire", "'", Some("[3:0]")),
        var("tb.r", 64, "real", "(", None),
        var("tb.cycles", 32, "wire", "*", Some("[31:0]")),
        var("tb.zbus", 4, "wire", "+", Some("[3:0]")),
        var("tb.dut.clk", 1, "wire", "\"", None),
        var("tb.dut.rst_n", 1, "wire", "#", None),
        var("tb.dut.en", 1, "wire", "$", None),
        var("tb.dut.count", 8, "wire", "%", Some("[7:0]")),
        var("tb.dut.wrap", 1, "wire", "&", None),
    ];
    assert_eq!(vars(&h), expected);
}

#[test]
fn lenient() {
    let src = "$scope interface bus $end\n$var logic 8 ! d [7 : 0] $end\n$attrbegin misc 07 clk 1 $end\n\
               $upscope $end\n$var wire 1 \" loose $end\n$enddefinitions $end\n";
    let h = Header::parse(src).expect("extensions are accepted");
    assert_eq!(h.scopes[0].kind, ScopeKind::Other("interface".into()));
    assert_eq!(
        vars(&h),
        vec![
            var("bus.d", 8, "logic", "!", Some("[7:0]")),
            var("loose", 1, "wire", "\"", None)
        ]
    );
    assert_eq!(h.scopes[0].vars, vec![0]);
    let h = Header::parse("$comment one $end\n$comment two $end\n$date $end\n$enddefinitions $end")
        .unwrap();
    assert_eq!(h.comments, vec!["one", "two"]);
    assert_eq!(h.date.as_deref(), Some(""));
}

const ERRORS: [(&str, &str); 10] = [
    (
        "$scope module top $end\n$var wire x # clk $end\n",
        "line 2: bad $var width",
    ),
    ("$var wire 0 # clk $end\n", "line 1: bad $var width"),
    ("$timescale 2ns $end\n", "line 1: bad $timescale"),
    ("$timescale 1 parsec $end\n", "line 1: bad $timescale"),
    (
        "$scope module $end\n",
        "line 1: expected a scope name, found `$end`",
    ),
    (
        "$scope module top $end\n$var wire 1 # clk\n$var wire 1 ! d $end\n",
        "line 3: expected $end, found `$var`",
    ),
    (
        "$upscope $end\n",
        "line 1: $upscope without a matching $scope",
    ),
    (
        "$scope module top $end\n$enddefinitions $end\n",
        "line 2: scope `top` is still open at $enddefinitions",
    ),
    (
        "$date today\n",
        "line 1: unexpected end of input, expected $end",
    ),
    ("#0\n", "line 1: expected a declaration command, found `#0`"),
];

#[test]
fn errors() {
    for (src, message) in ERRORS {
        let err = Header::parse(src).expect_err(src);
        assert_eq!(err.to_string(), message, "for {src:?}");
    }
    let err = Header::parse(ERRORS[0].0).unwrap_err();
    assert!(matches!(err.kind, ErrorKind::BadWidth(_)), "{err:?}");
    let err = Header::parse(ERRORS[2].0).unwrap_err();
    assert_eq!(
        err.kind,
        ErrorKind::BadTimescale(TimescaleError::Magnitude("2".into()))
    );
    let err = Header::parse(ERRORS[4].0).unwrap_err();
    assert_eq!(
        err.kind,
        ErrorKind::Unexpected {
            found: "$end".into(),
            expected: "a scope name"
        }
    );
    let err = Header::parse(ERRORS[6].0).unwrap_err();
    assert_eq!(
        err,
        ParseError {
            line: 1,
            kind: ErrorKind::UnbalancedUpscope
        }
    );
    let err = Header::parse(ERRORS[7].0).unwrap_err();
    assert_eq!(err.kind, ErrorKind::UnclosedScope("top".into()));
    let err = Header::parse(ERRORS[8].0).unwrap_err();
    assert_eq!(err.kind, ErrorKind::UnexpectedEof { expected: "$end" });
    let err = Header::parse("$scope module top $end\n").unwrap_err();
    assert_eq!(
        err.kind,
        ErrorKind::UnexpectedEof {
            expected: "$enddefinitions"
        }
    );
}

#[test]
fn error_chain() {
    let width = Header::parse(ERRORS[0].0).unwrap_err();
    assert!(
        width.source().is_some(),
        "BadWidth has the ParseIntError as its source"
    );
    assert_eq!(
        report(&width),
        "line 2: bad $var width: invalid digit found in string"
    );
    let zero = Header::parse(ERRORS[1].0).unwrap_err();
    assert_eq!(
        report(&zero),
        "line 1: bad $var width: number would be zero for non-zero type"
    );
    let scale = Header::parse(ERRORS[3].0).unwrap_err();
    assert_eq!(
        report(&scale),
        "line 1: bad $timescale: unknown time unit `parsec`"
    );
    for (src, message) in &ERRORS[4..] {
        let err = Header::parse(src).unwrap_err();
        assert!(err.source().is_none(), "{message} has no source");
        assert_eq!(report(&err), *message);
    }
}

#[test]
fn stops_after_enddefinitions() {
    let src =
        "$scope module t $end\n$var wire 1 ! a $end\n$upscope $end\n$enddefinitions $end\n#0\n1!\n";
    let mut lexer = Lexer::new(src);
    let header = parse_header(&mut lexer).expect("parses");
    assert_eq!(header.vars.len(), 1);
    assert_eq!(lexer.next(), Some(Token::Time(0)), "the first body token");
    assert_eq!(lexer.line(), 5);
    assert_eq!(
        lexer.next(),
        Some(Token::Scalar {
            value: '1',
            id: "!"
        })
    );
    let mut lexer = Lexer::new("$enddefinitions $end #0 1!");
    parse_header(&mut lexer).expect("parses");
    assert_eq!(lexer.rest(), " #0 1!");
}
