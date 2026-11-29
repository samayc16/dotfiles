//! Stage 4 checks: the query language. Read-only: `learn check` refreshes this file.

mod common;

use waves::header::TimeUnit;
use waves::query::{Agg, Answer, Edge, Expr, Query, QueryError, TimeLit, Window, logic_eq, truth};
use waves::trace::Trace;
use waves::value::Bit;

use Bit::{One, X, Z, Zero};

#[test]
fn bit_ops() {
    let all = [Zero, One, X, Z];
    let and = [
        [Zero, Zero, Zero, Zero],
        [Zero, One, X, X],
        [Zero, X, X, X],
        [Zero, X, X, X],
    ];
    let or = [
        [Zero, One, X, X],
        [One, One, One, One],
        [X, One, X, X],
        [X, One, X, X],
    ];
    for (i, a) in all.iter().enumerate() {
        for (j, b) in all.iter().enumerate() {
            assert_eq!(*a & *b, and[i][j], "{a:?} & {b:?}");
            assert_eq!(*a | *b, or[i][j], "{a:?} | {b:?}");
        }
    }
    assert_eq!([!Zero, !One, !X, !Z], [One, Zero, X, X]);
}

fn b(s: &str) -> Vec<Bit> {
    s.chars()
        .map(|c| Bit::from_char(c).expect("test data"))
        .collect()
}

#[test]
fn truth_and_eq() {
    assert_eq!(truth(&b("1")), One);
    assert_eq!(truth(&b("0")), Zero);
    assert_eq!(truth(&b("z")), X);
    assert_eq!(truth(&b("0x10")), One, "any 1 is true");
    assert_eq!(truth(&b("0x00")), X);
    assert_eq!(truth(&b(&"0".repeat(128))), Zero);
    assert_eq!(
        logic_eq(&b("1x00"), &b("0000")),
        Zero,
        "a definite mismatch"
    );
    assert_eq!(logic_eq(&b("1x00"), &b("1000")), X);
    assert_eq!(
        logic_eq(&b("0101"), &b("101")),
        One,
        "the shorter is zero-extended"
    );
    assert_eq!(logic_eq(&b("1101"), &b("101")), Zero);
    assert_eq!(logic_eq(&b("z"), &b("z")), X, "== never matches unknowns");
}

fn q(text: &str) -> Query {
    text.parse().unwrap_or_else(|e| panic!("{text:?}: {e}"))
}

fn sig(name: &str) -> Box<Expr> {
    Box::new(Expr::Signal(name.into()))
}

#[test]
fn parse_tree() {
    let cond = |text: &str| {
        q(&format!("rise(clk) where {text}"))
            .cond
            .expect("a condition")
    };
    assert_eq!(
        cond("a | b & c"),
        Expr::Or(sig("a"), Box::new(Expr::And(sig("b"), sig("c"))))
    );
    assert_eq!(
        cond("(a | b) & c"),
        Expr::And(Box::new(Expr::Or(sig("a"), sig("b"))), sig("c"))
    );
    assert_eq!(
        cond("!q == 3"),
        Expr::Not(Box::new(Expr::Eq(sig("q"), Box::new(Expr::Number(3)))))
    );
    assert_eq!(cond("a && b || c"), cond("a & b | c"));
    assert_eq!(
        cond("a & b & c"),
        Expr::And(Box::new(Expr::And(sig("a"), sig("b"))), sig("c"))
    );
    assert_eq!(
        cond("count != 0x1F"),
        Expr::Ne(sig("count"), Box::new(Expr::Number(31)))
    );
    assert_eq!(
        cond("x == 0b101"),
        Expr::Eq(sig("x"), Box::new(Expr::Number(5)))
    );
    assert_eq!(
        cond("x == 1_000"),
        Expr::Eq(sig("x"), Box::new(Expr::Number(1000)))
    );
    let full = q("first fall(tb.rst_n) where en in 10ns..2us");
    assert_eq!(full.agg, Agg::First);
    assert_eq!(
        (full.event.edge, full.event.signal.as_str()),
        (Edge::Fall, "tb.rst_n")
    );
    let ns = |value| {
        Some(TimeLit {
            value,
            unit: Some(TimeUnit::Ns),
        })
    };
    let us = |value| {
        Some(TimeLit {
            value,
            unit: Some(TimeUnit::Us),
        })
    };
    assert_eq!(
        full.window,
        Window {
            start: ns(10),
            end: us(2)
        }
    );
    assert_eq!(q("rise(a)").agg, Agg::List);
    assert_eq!(q("list change(a)").event.edge, Edge::Change);
    assert_eq!(
        q("rise(a) in 5..").window,
        Window {
            start: Some(TimeLit {
                value: 5,
                unit: None
            }),
            end: None
        }
    );
    assert_eq!(
        q("rise(a) in ..80ns").window,
        Window {
            start: None,
            end: ns(80)
        }
    );
    assert_eq!(q("rise(a) in ..").window, Window::default());
    assert_eq!(
        q("count rise(clk) where count == 3").cond,
        Some(Expr::Eq(sig("count"), Box::new(Expr::Number(3))))
    );
    assert_eq!(
        "25ns".parse(),
        Ok(TimeLit {
            value: 25,
            unit: Some(TimeUnit::Ns)
        })
    );
    assert_eq!(
        "25000".parse(),
        Ok(TimeLit {
            value: 25000,
            unit: None
        })
    );
}

const CANONICAL: [&str; 30] = [
    "rise(clk)",
    "count rise(clk)",
    "first fall(rst_n)",
    "last change(tb.dut.count)",
    "rise(clk) where en",
    "rise(clk) where !en",
    "rise(clk) where a & b",
    "rise(clk) where a | b",
    "rise(clk) where a | b & c",
    "rise(clk) where (a | b) & c",
    "rise(clk) where a & (b | c)",
    "rise(clk) where a & b & c",
    "rise(clk) where a & (b & c)",
    "rise(clk) where !(a & b)",
    "rise(clk) where !!a",
    "rise(clk) where !a == 3",
    "rise(clk) where (!a) == 3",
    "rise(clk) where count == 3",
    "rise(clk) where count != 0",
    "rise(clk) where (a & b) == 1",
    "rise(clk) where a == b",
    "rise(clk) where 1",
    "count rise(clk) where valid & ready",
    "rise(clk) in 10ns..2us",
    "rise(clk) in 5..",
    "rise(clk) in ..80ns",
    "count rise(clk) where en & !wrap in 20ns..60ns",
    "first rise(clk) where (a | b) & !(c | d) in 1s..",
    "last fall(x) where y == 18446744073709551615",
    "rise(a.b.c$d) where e_1 | f",
];

#[test]
fn display_round_trip() {
    for text in CANONICAL {
        let query = q(text);
        assert_eq!(query.to_string(), text, "canonical form");
        assert_eq!(
            query.to_string().parse::<Query>(),
            Ok(query.clone()),
            "{text} parses back"
        );
    }
    assert_eq!(
        q("list rise( clk )where a&&b||!c==0x1").to_string(),
        "rise(clk) where a & b | !c == 1"
    );
    let deep = q("rise(clk) where ((a))");
    assert_eq!(deep.to_string(), "rise(clk) where a");
}

#[test]
fn syntax_errors() {
    let cases = [
        ("", 0),
        ("count", 5),
        ("rise()", 5),
        ("rise(clk where", 9),
        ("count rise(clk) wher en", 16),
        ("rise(clk) where a @ b", 18),
        ("rise(clk) where a ==", 20),
        ("rise(clk) where a & & b", 20),
        ("rise(clk) in 3parsec..", 13),
        ("rise(clk) in 10..20..30", 19),
    ];
    for (text, at) in cases {
        match text.parse::<Query>() {
            Err(QueryError::Syntax { at: got, message }) => {
                assert_eq!(got, at, "where {text:?} fails ({message})");
                let shown = QueryError::Syntax { at, message }.to_string();
                assert!(
                    shown.starts_with(&format!("query syntax error at column {}: ", at + 1)),
                    "{shown}"
                );
            }
            other => panic!("{text:?} should be a syntax error, got {other:?}"),
        }
    }
}

fn load(name: &str) -> Trace {
    Trace::parse(&common::fixture(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

#[test]
fn resolve() {
    let (i, v) = (load(common::ICARUS), load(common::VERILATOR));
    assert_eq!(
        i.resolve("tb.dut.count"),
        Ok(i.signal("tb.dut.count").unwrap())
    );
    assert_eq!(
        i.resolve("dut.count"),
        Ok(i.signal("tb.dut.count").unwrap())
    );
    assert_eq!(
        i.resolve("clk"),
        Ok(i.signal("tb.clk").unwrap()),
        "tb.clk and tb.dut.clk are aliases"
    );
    let ambiguous = QueryError::Ambiguous {
        name: "count".into(),
        candidates: vec!["tb.count".into(), "tb.dut.count".into()],
    };
    assert_eq!(i.resolve("count"), Err(ambiguous.clone()));
    assert_eq!(
        ambiguous.to_string(),
        "`count` matches tb.count, tb.dut.count"
    );
    assert_eq!(
        v.resolve("count"),
        Ok(v.signal("tb.count").unwrap()),
        "Verilator aliases them"
    );
    assert_eq!(
        i.resolve("ount"),
        Err(QueryError::UnknownSignal("ount".into()))
    );
    assert_eq!(
        QueryError::UnknownSignal("ount".into()).to_string(),
        "no signal matches `ount`"
    );
    let real = q("rise(clk) where r").run(&i);
    assert_eq!(real, Err(QueryError::RealSignal("r".into())));
    assert_eq!(
        q("rise(r)").run(&i),
        Err(QueryError::RealSignal("r".into()))
    );
}

fn answer(trace: &Trace, text: &str) -> Answer {
    q(text).run(trace).unwrap_or_else(|e| panic!("{text}: {e}"))
}

#[test]
fn answers() {
    let (i, v) = (load(common::ICARUS), load(common::VERILATOR));
    let both = [
        ("count rise(clk)", Answer::Count(11)),
        ("count fall(clk)", Answer::Count(12)),
        (
            "rise(clk) where !en & rst_n",
            Answer::Times(vec![15000, 65000, 75000]),
        ),
        (
            "count rise(clk) where en & !wrap in 20ns..60ns",
            Answer::Count(4),
        ),
        ("first rise(clk) where en", Answer::Time(Some(25000))),
        (
            "last rise(clk) where en in ..80ns",
            Answer::Time(Some(55000)),
        ),
        (
            "rise(dut.count)",
            Answer::Times(vec![25000, 45000, 85000, 105000]),
        ),
        ("count rise(clk) where clk", Answer::Count(0)),
        ("first rise(wrap)", Answer::Time(None)),
        ("count rise(rst_n)", Answer::Count(1)),
        ("count fall(rst_n)", Answer::Count(1)),
        ("count rise(clk) where zbus == 0xa", Answer::Count(7)),
        ("count rise(clk) where tb.count == 2", Answer::Count(1)),
    ];
    for (text, expected) in both {
        assert_eq!(answer(&i, text), expected, "Icarus: {text}");
        assert_eq!(answer(&v, text), expected, "Verilator: {text}");
    }
    assert_eq!(
        answer(&i, "count rise(clk) where zbus != 0xa"),
        Answer::Count(0),
        "z is unknown"
    );
    assert_eq!(
        answer(&v, "count rise(clk) where zbus != 0xa"),
        Answer::Count(4),
        "2-state: z is 0"
    );
    assert_eq!(
        answer(&v, "count rise(clk) where count == 3"),
        Answer::Count(1)
    );
    assert!(
        q("count rise(clk) where count == 3").run(&i).is_err(),
        "ambiguous on Icarus"
    );
    assert_eq!(
        answer(&i, "count change(tb.count)"),
        Answer::Count(8),
        "x to 0 counts; the first x does not"
    );
}

#[test]
fn windows() {
    let i = load(common::ICARUS);
    assert_eq!(answer(&i, "count rise(clk) in 5ns..15ns"), Answer::Count(1));
    assert_eq!(
        answer(&i, "count rise(clk) in 5001..15001"),
        Answer::Count(1)
    );
    assert_eq!(answer(&i, "count rise(clk) in 100ns.."), Answer::Count(1));
    assert_eq!(answer(&i, "count rise(clk) in ..5ns"), Answer::Count(0));
    assert_eq!(
        answer(&i, "count fall(clk) in ..5ns"),
        Answer::Count(1),
        "the x to 0 at #0"
    );
    assert_eq!(
        answer(&i, "rise(clk) in 25ns..36ns"),
        Answer::Times(vec![25000, 35000]),
        "an edge at the start"
    );
    assert_eq!(
        answer(&i, "first rise(clk) in 26ns.."),
        Answer::Time(Some(35000))
    );
    assert_eq!(
        q("rise(clk) in 100fs..").run(&i),
        Err(QueryError::NotWhole(TimeLit {
            value: 100,
            unit: Some(TimeUnit::Fs)
        }))
    );
    let bare = Trace::parse("$scope module t $end\n$var wire 1 ! a $end\n$upscope $end\n$enddefinitions $end\n#0 0! #5 1!\n")
        .expect("a dump without $timescale");
    assert_eq!(
        q("rise(a) in 1ns..").run(&bare),
        Err(QueryError::NoTimescale)
    );
    assert_eq!(answer(&bare, "rise(a) in 1.."), Answer::Times(vec![5]));
    let ps = Some(waves::header::Timescale {
        magnitude: 1,
        unit: TimeUnit::Ps,
    });
    assert_eq!(
        TimeLit {
            value: 25,
            unit: Some(TimeUnit::Ns)
        }
        .ticks(ps),
        Ok(25000)
    );
    assert_eq!(
        TimeLit {
            value: 7,
            unit: None
        }
        .ticks(None),
        Ok(7)
    );
}

#[test]
fn events_outlive_the_query() {
    let trace = load(common::ICARUS);
    let events = {
        let query: Query = "rise(clk) where en".parse().unwrap();
        query.events(&trace).unwrap()
    };
    assert_eq!(events.count(), 7);
    let last = q("rise(clk) where en").events(&trace).unwrap().next_back();
    assert_eq!(last, Some(105000), "events() can be read from the back");
}
