//! The Newton iteration limit of a transient timepoint (D-0078,
//! issue #24). ngspice raises every `NIiter` limit below 100 to 100
//! (`niiter.c:38-39`), so its transient effectively runs at
//! `ITL4 = 100`; the Dune profile does the same, the SPICE3 profile
//! keeps the 3f5's `ITL4 = 10`.
//!
//! The deck is an astable multivibrator whose BJT model stores no
//! charge. With the coupling capacitors as the only dynamics each flip
//! is a jump: past the regenerative threshold there is no solution
//! near the last accepted point at any step size, and Newton has to
//! land on the far branch. Ten iterations are not enough — the step
//! shrinks to `delmin` and the run ends in "timestep too small".

use dune_core::{Circuit, Error, Options, Solution};

fn deck() -> String {
    let path = format!(
        "{}/../../corpus/regress/astable_nocap.cir",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn run(opts: &Options) -> Result<Solution, Error> {
    let parsed = dune_netlist::parse_str("astable_nocap.cir", &deck());
    assert!(parsed.is_clean(), "{:?}", parsed.diags);
    let (ckt, _) = Circuit::from_netlist(&parsed.netlist).unwrap();
    ckt.run(&parsed.netlist.analyses[0], opts)
        .map(|(mut sols, _)| sols.remove(0))
}

/// The flips of the pair: sign changes of `v(col_a) - v(col_b)` that
/// are a jump of more than a volt between two timepoints.
fn flips(sol: &Solution) -> usize {
    let (a, b) = (
        sol.column("v(col_a)").unwrap(),
        sol.column("v(col_b)").unwrap(),
    );
    let d: Vec<f64> = a.iter().zip(b).map(|(a, b)| a - b).collect();
    d.windows(2)
        .filter(|w| w[0] * w[1] < 0.0 && (w[1] - w[0]).abs() > 1.0)
        .count()
}

#[test]
fn the_dune_profile_crosses_the_regenerative_jumps() {
    let sol = run(&Options::default()).expect("the transient must reach TSTOP");
    let t = sol.column("time").unwrap();
    assert!(
        (t[t.len() - 1] - 1e-3).abs() < 1e-9,
        "ended at {:e}",
        t[t.len() - 1]
    );
    // ngspice-47 flips three times in this window, swinging between
    // -2.673 V and +2.676 V.
    assert_eq!(flips(&sol), 3);
    let (a, b) = (
        sol.column("v(col_a)").unwrap(),
        sol.column("v(col_b)").unwrap(),
    );
    let swing = a.iter().zip(b).map(|(a, b)| a - b);
    let (lo, hi) = swing.fold((f64::MAX, f64::MIN), |(lo, hi), d| (lo.min(d), hi.max(d)));
    assert!(
        (lo + 2.673).abs() < 0.01 && (hi - 2.676).abs() < 0.01,
        "{lo} {hi}"
    );
}

/// An explicit `ITL4` above the floor is honoured; one below it is
/// raised to it, as in ngspice.
#[test]
fn an_itl4_below_the_floor_is_raised() {
    let o = Options {
        itl4: 5,
        ..Options::default()
    };
    assert_eq!(flips(&run(&o).unwrap()), 3);
}

/// The SPICE3 profile keeps the 3f5 limit, and with it the 3f5
/// outcome: the first flip, at 672 us, cannot be crossed.
#[test]
fn the_spice3_profile_keeps_itl4() {
    match run(&Options::spice3()) {
        Err(Error::Timestep { time }) => assert!((time - 6.7226e-4).abs() < 1e-7, "{time:e}"),
        other => panic!("expected a timestep failure, got {:?}", other.map(|_| ())),
    }
    // The limit is the option's: raised by hand, the same profile runs.
    let o = Options {
        itl4: 100,
        ..Options::spice3()
    };
    assert_eq!(flips(&run(&o).unwrap()), 3);
}
