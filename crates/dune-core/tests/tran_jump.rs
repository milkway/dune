//! The regenerative jump of a transient (D-0079, issue #24).
//!
//! The deck is the astable multivibrator of capacitance-free BJTs of
//! `tran_iter_floor.rs` with a zero-volt current probe in series with
//! every BJT pin. Each flip is a fold: past it the solution next to
//! the accepted point does not exist at any step size. Without the
//! probes a Newton iterate lands on the far branch by chance within
//! the 100 iterations of D-0078; with their branch currents in the
//! convergence test it does not, and the 3f5 and ngspice-47 both end
//! in "timestep too small". The Dune profile solves the timepoint by
//! pseudo-transient continuation (`Engine::jump_solve`).

use dune_core::{Circuit, Error, Method, Options, Solution};

fn deck() -> String {
    let path = format!(
        "{}/../../corpus/regress/astable_probed.cir",
        env!("CARGO_MANIFEST_DIR")
    );
    std::fs::read_to_string(&path).unwrap_or_else(|e| panic!("{path}: {e}"))
}

fn run(opts: &Options) -> Result<Solution, Error> {
    let parsed = dune_netlist::parse_str("astable_probed.cir", &deck());
    assert!(parsed.is_clean(), "{:?}", parsed.diags);
    let (ckt, _) = Circuit::from_netlist(&parsed.netlist).unwrap();
    ckt.run(&parsed.netlist.analyses[0], opts)
        .map(|(mut sols, _)| sols.remove(0))
}

/// The instants, in microseconds, of the flips of the pair: sign
/// changes of `v(col_a) - v(col_b)` that are a jump of more than a
/// volt between two timepoints.
fn flips(sol: &Solution) -> Vec<f64> {
    let (t, a, b) = (
        sol.column("time").unwrap(),
        sol.column("v(col_a)").unwrap(),
        sol.column("v(col_b)").unwrap(),
    );
    let d: Vec<f64> = a.iter().zip(b).map(|(a, b)| a - b).collect();
    (1..d.len())
        .filter(|&k| d[k - 1] * d[k] < 0.0 && (d[k] - d[k - 1]).abs() > 1.0)
        .map(|k| t[k] * 1e6)
        .collect()
}

/// The flips of ngspice-47 on the same circuit WITHOUT the probes
/// (`astable_nocap.cir` run to 3 ms), which it completes; the first
/// flip, at 672.26 us, is the one both simulators die at once the
/// probes are in.
const NGSPICE_UNPROBED: [f64; 15] = [
    672.26, 812.2838, 954.2224, 1124.9520, 1267.5784, 1438.3260, 1580.9529, 1751.7007, 1894.3276,
    2065.0752, 2207.7020, 2378.4498, 2521.0767, 2691.8243, 2834.4512,
];

fn assert_flips(sol: &Solution, tol: f64) {
    let t = sol.column("time").unwrap();
    assert!(
        (t[t.len() - 1] - 3e-3).abs() < 1e-9,
        "ended at {:e}",
        t[t.len() - 1]
    );
    let got = flips(sol);
    assert_eq!(got.len(), NGSPICE_UNPROBED.len(), "{got:?}");
    for (g, w) in got.iter().zip(NGSPICE_UNPROBED) {
        assert!((g - w).abs() < tol, "flip at {g} us, expected {w} us");
    }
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

#[test]
fn the_dune_profile_solves_every_jump() {
    assert_flips(&run(&Options::default()).expect("must reach TSTOP"), 0.05);
}

/// The jump is the profile's, not the integration method's.
#[test]
fn trapezoidal_and_gear_solve_them_too() {
    for (method, tol) in [(Method::Trapezoidal, 0.05), (Method::Gear, 0.2)] {
        let o = Options {
            method: Some(method),
            ..Options::default()
        };
        assert_flips(&run(&o).expect("must reach TSTOP"), tol);
    }
}

/// The SPICE3 profile keeps the 3f5 outcome: a flip cannot be crossed.
/// At the 3f5's ten iterations it is the first one; with ngspice's 100
/// a flip may be crossed by chance (which one depends on the rounding
/// of the linear solver), and the run still dies at a later one, as
/// ngspice-47 does.
#[test]
fn the_spice3_profile_has_no_jump_solve() {
    for itl4 in [10, 100] {
        let o = Options {
            itl4,
            ..Options::spice3()
        };
        let died_at = match run(&o) {
            Err(Error::Timestep { time }) => time * 1e6,
            other => panic!("expected a timestep failure, got {:?}", other.map(|_| ())),
        };
        let flips: &[f64] = if itl4 == 10 {
            &NGSPICE_UNPROBED[..1]
        } else {
            &NGSPICE_UNPROBED
        };
        assert!(
            flips.iter().any(|f| (died_at - f).abs() < 0.1),
            "died at {died_at} us"
        );
    }
}
