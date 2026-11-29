//! Stage 3 checks: four-state values over time. Read-only: `learn check` refreshes this file.

mod common;

use waves::error::report;
use waves::trace::{Change, Trace};
use waves::value::{Bit, Value, ValueError};

fn v(s: &str) -> Value {
    s.parse()
        .unwrap_or_else(|e| panic!("{s:?} should parse: {e:?}"))
}

fn bits(s: &str) -> Value {
    Value::Vector(
        s.chars()
            .map(|c| Bit::from_char(c).expect("test data"))
            .collect(),
    )
}

#[test]
fn value_from_str() {
    use Bit::*;
    assert_eq!(v("0"), Value::Bit(Zero));
    assert_eq!(v("1"), Value::Bit(One));
    assert_eq!(v("x"), Value::Bit(X));
    assert_eq!(v("X"), Value::Bit(X));
    assert_eq!(v("Z"), Value::Bit(Z));
    assert_eq!(v("b1010"), Value::Vector(vec![One, Zero, One, Zero]));
    assert_eq!(v("B1x"), Value::Vector(vec![One, X]));
    assert_eq!(v("r1.5"), Value::Real(1.5));
    assert_eq!(v("r-2e3"), Value::Real(-2000.0));
    let errors = [
        ("", ValueError::Empty),
        ("b", ValueError::Empty),
        ("b102", ValueError::BadChar('2')),
        ("2", ValueError::BadChar('2')),
        ("10", ValueError::BadChar('0')),
        ("rabc", ValueError::BadReal("abc".into())),
    ];
    for (text, err) in errors {
        assert_eq!(text.parse::<Value>(), Err(err), "{text:?}");
    }
    assert_eq!(Value::from_bits("x0z"), Ok(bits("x0z")));
    assert_eq!(Value::from_real("0.25"), Ok(Value::Real(0.25)));
    assert_eq!(ValueError::Empty.to_string(), "empty value");
    assert_eq!(
        ValueError::BadChar('2').to_string(),
        "`2` is not 0, 1, x or z"
    );
    assert_eq!(
        ValueError::BadReal("abc".into()).to_string(),
        "`abc` is not a real number"
    );
    assert_eq!(
        ValueError::TooWide { bits: 5, width: 4 }.to_string(),
        "5 bits don't fit in 4"
    );
}

#[test]
fn fit_extension() {
    let cases = [
        ("b1", 4, "4'h1"),
        ("bx", 4, "4'bxxxx"),
        ("bz0", 4, "4'bzzz0"),
        ("b10", 4, "4'h2"),
        ("1", 4, "4'h1"),
        ("b0", 8, "8'h00"),
        ("b1111", 4, "4'hf"),
        ("x", 3, "3'bxxx"),
    ];
    for (text, width, shown) in cases {
        let fitted = v(text).fit(width).expect(text);
        assert_eq!(fitted.to_string(), shown, "{text} to {width} bits");
        assert_eq!(fitted.bits().len(), width as usize);
    }
    assert_eq!(v("b1").fit(1), Ok(Value::Bit(Bit::One)));
    assert_eq!(v("z").fit(1), Ok(Value::Bit(Bit::Z)));
    assert_eq!(
        v("b1x").fit(1),
        Err(ValueError::TooWide { bits: 2, width: 1 })
    );
    assert_eq!(
        v("b10101").fit(4),
        Err(ValueError::TooWide { bits: 5, width: 4 })
    );
    assert_eq!(v("r0.5").fit(64), Ok(Value::Real(0.5)));
}

#[test]
fn value_display() {
    let cases = [
        ("b00001010", "8'h0a"),
        ("b111111111", "9'h1ff"),
        ("b101", "3'h5"),
        ("bxz10", "4'bxz10"),
    ];
    for (text, shown) in cases {
        assert_eq!(v(text).to_string(), shown);
    }
    assert_eq!(v("x").to_string(), "x");
    assert_eq!(v("1").to_string(), "1");
    assert_eq!(v("r0.5").to_string(), "0.5");
    assert_eq!(v("b1").to_string(), "1'h1");
}

#[test]
fn to_u64() {
    assert_eq!(v("b1010").to_u64(), Some(10));
    assert_eq!(v("1").to_u64(), Some(1));
    let wide = format!("b{}{}", "0".repeat(64), "1".repeat(64));
    assert_eq!(
        v(&wide).to_u64(),
        Some(u64::MAX),
        "128 bits, the top 64 zero"
    );
    let too_wide = format!("b1{}", "0".repeat(64));
    assert_eq!(v(&too_wide).to_u64(), None, "65 significant bits");
    assert_eq!(v("b1x").to_u64(), None);
    assert_eq!(v("z").to_u64(), None);
    assert_eq!(v("r1.0").to_u64(), None);
}

fn load(name: &str) -> Trace {
    Trace::parse(&common::fixture(name)).unwrap_or_else(|e| panic!("{name}: {e}"))
}

fn shown(trace: &Trace, path: &str, at: u64, before: bool) -> String {
    let id = trace
        .signal(path)
        .unwrap_or_else(|| panic!("no signal {path}"));
    let value = if before {
        trace.value_before(id, at)
    } else {
        trace.value_at(id, at)
    };
    value.map_or("None".to_string(), Value::to_string)
}

fn changes(trace: &Trace, path: &str) -> Vec<(u64, String)> {
    let id = trace
        .signal(path)
        .unwrap_or_else(|| panic!("no signal {path}"));
    trace
        .changes(id)
        .iter()
        .map(|c| (c.time, c.value.to_string()))
        .collect()
}

fn clock(times: impl Iterator<Item = u64>) -> Vec<(u64, String)> {
    times.map(|t| (t, ((t / 5000) % 2).to_string())).collect()
}

#[test]
fn icarus_trace() {
    let t = load(common::ICARUS);
    assert_eq!((t.signal_count(), t.end_time()), (10, 112000));
    let at = [
        (0, "8'bxxxxxxxx"),
        (4999, "8'bxxxxxxxx"),
        (5000, "8'h00"),
        (25000, "8'h01"),
        (112000, "8'h07"),
    ];
    for (time, value) in at {
        assert_eq!(
            shown(&t, "tb.count", time, false),
            value,
            "tb.count at {time}"
        );
    }
    assert_eq!(shown(&t, "tb.count", 0, true), "None");
    assert_eq!(shown(&t, "tb.count", 25000, true), "8'h00");
    assert_eq!(shown(&t, "tb.zbus", 0, false), "4'bzzzz");
    assert_eq!(shown(&t, "tb.zbus", 22000, false), "4'ha");
    assert_eq!(shown(&t, "tb.zbus", 62000, false), "4'bzzzz");
    assert_eq!(shown(&t, "tb.r", 0, false), "0.5");
    assert_eq!(shown(&t, "tb.r", 62000, false), "1.25");
    assert_eq!(t.signal("tb.clk"), t.signal("tb.dut.clk"));
    assert_ne!(t.signal("tb.count"), t.signal("tb.dut.count"));
    assert_eq!(changes(&t, "tb.clk"), clock((0..=110000).step_by(5000)));
    let cycles: Vec<(u64, String)> = (0..12)
        .map(|n| {
            (
                if n == 0 { 0 } else { 5000 + (n - 1) * 10000 },
                format!("32'h{n:08x}"),
            )
        })
        .collect();
    assert_eq!(changes(&t, "tb.cycles"), cycles);
    assert!(t.is_real(t.signal("tb.r").unwrap()));
    assert_eq!(t.width(t.signal("tb.count").unwrap()), 8);
    let paths: Vec<&str> = t.paths().map(|(p, _)| p).collect();
    assert_eq!(paths.len(), 14);
    assert_eq!(paths[0], "tb.zbus");
}

#[test]
fn verilator_trace() {
    let t = load(common::VERILATOR);
    assert_eq!((t.signal_count(), t.end_time()), (9, 112000));
    for (time, value) in [
        (0, "8'h00"),
        (4999, "8'h00"),
        (5000, "8'h00"),
        (25000, "8'h01"),
    ] {
        assert_eq!(
            shown(&t, "tb.count", time, false),
            value,
            "tb.count at {time}"
        );
    }
    assert_eq!(shown(&t, "tb.count", 25000, true), "8'h00");
    assert_eq!(shown(&t, "tb.zbus", 0, false), "4'h0");
    assert_eq!(shown(&t, "tb.zbus", 22000, false), "4'ha");
    assert_eq!(shown(&t, "tb.r", 62000, false), "1.25");
    assert_eq!(
        t.signal("tb.count"),
        t.signal("tb.dut.count"),
        "Verilator aliases the two"
    );
    assert_eq!(changes(&t, "tb.clk"), clock((0..=110000).step_by(5000)));
}

#[test]
fn four_vs_two_state() {
    let (i, v) = (load(common::ICARUS), load(common::VERILATOR));
    for path in ["tb.clk", "tb.en", "tb.rst_n", "tb.wrap", "tb.cycles"] {
        assert_eq!(changes(&i, path), changes(&v, path), "{path}");
    }
    for path in ["tb.count", "tb.nib"] {
        let after = |t: &Trace| {
            changes(t, path)
                .into_iter()
                .filter(|(time, _)| *time >= 25000)
                .collect::<Vec<_>>()
        };
        assert_eq!(after(&i), after(&v), "{path} once it is known");
    }
    let z: Vec<(u64, String)> = changes(&i, "tb.zbus");
    let two: Vec<(u64, String)> = changes(&v, "tb.zbus");
    assert_eq!(z.len(), two.len());
    for ((ti, vi), (tv, vv)) in z.iter().zip(&two) {
        assert_eq!(ti, tv);
        if vi == "4'bzzzz" {
            assert_eq!(vv, "4'h0")
        } else {
            assert_eq!(vi, vv)
        }
    }
}

fn assert_invariant(trace: &Trace, what: &str) {
    for (path, id) in trace.paths() {
        for pair in trace.changes(id).windows(2) {
            let [a, b]: &[Change; 2] = pair.try_into().unwrap();
            assert!(
                a.time < b.time,
                "{what}: {path} has times {} then {}",
                a.time,
                b.time
            );
            assert!(
                a.value != b.value,
                "{what}: {path} repeats {} at {}",
                b.value,
                b.time
            );
        }
    }
}

#[test]
fn invariant() {
    assert_invariant(&load(common::ICARUS), "Icarus");
    assert_invariant(&load(common::VERILATOR), "Verilator");
    for seed in 1..=3 {
        let trace = Trace::parse(&common::generated(seed, 500)).expect("the generated dump parses");
        assert_invariant(&trace, "a generated dump");
        assert_eq!(trace.end_time(), 2500);
    }
}

const HEAD: &str = "$timescale 1ns $end\n$scope module t $end\n$var wire 1 ! a $end\n\
                    $var wire 4 $ v $end\n$upscope $end\n$enddefinitions $end\n";

/// (time, value as shown) for each change of a signal.
type Changes = Vec<(u64, String)>;

fn a_and_v(body: &str) -> (Changes, Changes) {
    let trace = Trace::parse(&format!("{HEAD}{body}")).unwrap_or_else(|e| panic!("{body:?}: {e}"));
    (changes(&trace, "t.a"), changes(&trace, "t.v"))
}

fn tv(list: &[(u64, &str)]) -> Vec<(u64, String)> {
    list.iter().map(|(t, s)| (*t, s.to_string())).collect()
}

#[test]
fn glitches_and_repeats() {
    let (a, v) = a_and_v(
        "#0\n$dumpvars\n0!\nbx $\n$end\n#5\n1!\n$comment\nnote\n#7 inside\n$end\n#10\n0!\nb1 $\n#10\n1!\n#12\n1!\n",
    );
    assert_eq!(
        a,
        tv(&[(0, "0"), (5, "1")]),
        "the 0 and 1 at #10 cancel out; #12 repeats"
    );
    assert_eq!(v, tv(&[(0, "4'bxxxx"), (10, "4'h1")]));
    let (a, v) = a_and_v("#0\n1!\n#3\n0!\n1!\n#4\nb10 $\n#4\nb0010 $\n");
    assert_eq!(
        a,
        tv(&[(0, "1")]),
        "#3's 0 is replaced by 1, which repeats #0"
    );
    assert_eq!(v, tv(&[(4, "4'h2")]));
    let (a, _) = a_and_v("#0 1! #1 0! #2 1!\n");
    assert_eq!(a, tv(&[(0, "1"), (1, "0"), (2, "1")]));
    let (a, v) = a_and_v("#0\n$dumpoff\nx!\nbx $\n$end\n#9\n$dumpon\n1!\nb1 $\n$end\n");
    assert_eq!(a, tv(&[(0, "x"), (9, "1")]));
    assert_eq!(v, tv(&[(0, "4'bxxxx"), (9, "4'h1")]));
    let (a, _) = a_and_v("1!\n#4\n0!\n");
    assert_eq!(a, tv(&[(0, "1"), (4, "0")]), "before any #, time is 0");
    let (a, _) = a_and_v("#0 1! $attrbegin x 1! $end #3 0!\n");
    assert_eq!(
        a,
        tv(&[(0, "1"), (3, "0")]),
        "an unknown command is skipped"
    );
}

const BODY_ERRORS: [(&str, &str); 8] = [
    (
        "#0\n1!\n#5\n0!\n#3\n1!\n",
        "line 11: time goes backwards from #5 to #3",
    ),
    (
        "#0\n1!\n#5\n2!\n",
        "line 10: expected a value change or #time, found `2!`",
    ),
    ("#0\n1!\n#5\n1?\n", "line 10: unknown id code `?`"),
    ("#0\nb10101 $\n", "line 8: bad value: 5 bits don't fit in 4"),
    ("#0\nr1.5 !\n", "line 8: wrong kind of value for `!`"),
    (
        "#0\n1!\n#7\n$scope module x $end\n",
        "line 10: expected a value change or #time, found `$scope`",
    ),
    ("#0\nb012 $\n", "line 8: bad value: `2` is not 0, 1, x or z"),
    (
        "#0\n$dumpvars\n1!\nb1",
        "line 10: expected a value change or #time, found `b1`",
    ),
];

#[test]
fn body_errors() {
    for (body, message) in BODY_ERRORS {
        let err = Trace::parse(&format!("{HEAD}{body}")).expect_err(body);
        assert_eq!(report(&err), message, "for the body {body:?}");
    }
    let header_error = Trace::parse("$var wire 0 ! a $end\n").expect_err("a bad header");
    assert_eq!(header_error.to_string(), "line 1: bad $var width");
}

#[test]
fn truncated() {
    let (a, _) = a_and_v("#0\n1!\n$comment\n#4\n0!\n");
    assert_eq!(a, tv(&[(0, "1")]), "a body that ends inside $comment");
    let (a, v) = a_and_v("#0\n$dumpvars\n1!\nb1 $\n");
    assert_eq!(
        (a, v),
        (tv(&[(0, "1")]), tv(&[(0, "4'h1")])),
        "a body that ends inside $dumpvars"
    );
}
