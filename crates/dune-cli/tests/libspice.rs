//! `libspice.m4` (issue #25, level B): a figure drawn with
//! Circuit_macros, unchanged, gives a deck.
//!
//! These tests need Circuit_macros itself, which dune does not ship:
//! they look in `$CIRCUIT_MACROS` and in TeX Live, and pass without
//! testing anything when it is not there (as on CI).

use std::path::PathBuf;
use std::process::Command;

fn circuit_macros() -> Option<PathBuf> {
    let from_env = std::env::var_os("CIRCUIT_MACROS").map(PathBuf::from);
    // asked for by name (CI does): it must be there, not skipped
    if let Some(dir) = &from_env {
        assert!(
            dir.join("libcct.m4").is_file(),
            "CIRCUIT_MACROS={} has no libcct.m4",
            dir.display()
        );
    }
    let texlive = (2020..=2030)
        .rev()
        .map(|y| format!("/usr/local/texlive/{y}/texmf-dist/doc/latex/circuit-macros"))
        .map(PathBuf::from);
    from_env
        .into_iter()
        .chain(texlive)
        .find(|d| d.join("libcct.m4").is_file())
}

fn deck(figure: &str) -> Option<String> {
    let Some(cm) = circuit_macros() else {
        eprintln!("Circuit_macros not found: {figure} not tested");
        return None;
    };
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/cm");
    let out = Command::new(env!("CARGO_BIN_EXE_dune"))
        .current_dir(&dir)
        .args(["pic", "--m4", "-I"])
        .arg(&cm)
        .args(["svg.m4", figure])
        .output()
        .unwrap();
    let err = String::from_utf8_lossy(&out.stderr);
    assert!(out.status.success(), "{figure}: {err}");
    assert!(err.is_empty(), "{figure}: {err}");
    Some(String::from_utf8(out.stdout).unwrap())
}

#[test]
fn an_rc_circuit_drawn_by_circuit_macros() {
    let Some(deck) = deck("rc.m4") else { return };
    assert_eq!(
        deck,
        "\
* netlist extracted by dune-pic
V1 n1 0 DC 0 AC 1
R1 n1 Out 1k
C1 Out 0 1u
.ac dec 10 1 100k
.print ac vm(Out)
.end
"
    );
}

#[test]
fn an_rlc_circuit_with_a_branch_and_a_diode() {
    let Some(deck) = deck("rlc.m4") else { return };
    assert_eq!(
        deck,
        "\
* netlist extracted by dune-pic
V1 n1 0 PULSE(0 5 0 1n 1n 1m 2m)
L1 n1 n2 1m
R1 n2 Out 10
C1 Out 0 1u
D1 Out 0 dmod
.model dmod d
.tran 10u 4m
.end
"
    );
}

/// `dune pic --run` on `figure`; `None` without Circuit_macros.
fn run(figure: &str) -> Option<String> {
    let cm = circuit_macros()?;
    let dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/cm");
    let out = Command::new(env!("CARGO_BIN_EXE_dune"))
        .current_dir(&dir)
        .args(["pic", "--run", "--m4", "-I"])
        .arg(&cm)
        .args(["svg.m4", figure])
        .output()
        .unwrap();
    assert!(
        out.status.success(),
        "{figure}: {}",
        String::from_utf8_lossy(&out.stderr)
    );
    Some(String::from_utf8(out.stdout).unwrap())
}

/// The number after `name =` in an operating-point listing.
fn op_value(listing: &str, name: &str) -> f64 {
    listing
        .lines()
        .find_map(|l| l.trim().strip_prefix(name)?.trim().strip_prefix('='))
        .unwrap_or_else(|| panic!("no {name} in\n{listing}"))
        .trim()
        .parse()
        .unwrap()
}

/// The circuit simulates: at the corner frequency of R = 1k, C = 1u
/// (159 Hz) the output is 1/sqrt(2) of the input.
#[test]
fn the_rc_circuit_runs() {
    let Some(text) = run("rc.m4") else { return };
    let row = text
        .lines()
        .find(|l| l.contains("1.584893e+02"))
        .unwrap_or_else(|| panic!("{text}"));
    let vm: f64 = row.split_whitespace().nth(2).unwrap().parse().unwrap();
    assert!((vm - 0.7086).abs() < 1e-3, "{row}");
}

#[test]
fn a_bipolar_transistor_has_its_pins_in_card_order() {
    let Some(deck) = deck("ce.m4") else { return };
    assert_eq!(
        deck,
        "\
* netlist extracted by dune-pic
Q1 Out n1 0 qn
Rb n1 In 100k
Vb In 0 DC 1
Rc Out Vcc 1k
Vs Vcc 0 DC 5
.model qn npn(bf=100)
.op
.end
"
    );
    // bf = 100: the collector current is a hundred times the base's
    let op = run("ce.m4").unwrap();
    let ratio = op_value(&op, "i(vs)") / op_value(&op, "i(vb)");
    assert!((ratio - 100.0).abs() < 0.01, "{ratio}\n{op}");
}

#[test]
fn a_cmos_inverter_inverts() {
    let Some(deck) = deck("inv.m4") else { return };
    assert!(
        deck.contains(
            "M1 Out In 0 0 nch W=1u L=1u\nM2 Out In Vdd Vdd pch W=2u L=1u\nV1 Vdd 0 DC 3.3\nV2 In 0 DC 0\n"
        ),
        "{deck}"
    );
    let sweep = run("inv.m4").unwrap();
    let out_at = |index: &str| -> f64 {
        let row = sweep
            .lines()
            .find(|l| l.split_whitespace().next() == Some(index))
            .unwrap_or_else(|| panic!("{sweep}"));
        row.split_whitespace().nth(2).unwrap().parse().unwrap()
    };
    assert!((out_at("0") - 3.3).abs() < 1e-3); // input 0: output high
    assert!(out_at("33").abs() < 1e-3); // input 3.3: output low
}

#[test]
fn an_opamp_is_a_subcircuit_with_its_inputs_in_order() {
    let Some(deck) = deck("opamp.m4") else { return };
    assert!(deck.contains("X1 0 Sum Out ideal\n"), "{deck}");
    // an inverting amplifier of gain -10 with 0.1 V in
    let op = run("opamp.m4").unwrap();
    assert!((op_value(&op, "v(out)") + 1.0).abs() < 1e-3, "{op}");
}

#[test]
fn coupled_windings_and_a_controlled_source() {
    let Some(deck) = deck("xfmr.m4") else { return };
    assert_eq!(
        deck,
        "\
* netlist extracted by dune-pic
L1 In 0 10m
L2 Sec 0 40m
K1 L1 L2 0.999
V1 In 0 DC 0 AC 1
R1 Sec 0 1k
E1 Out 0 Sec 0 2
R2 Out 0 1k
.ac dec 1 1k 10k
.print ac vm(Sec) vm(Out)
.end
"
    );
    // turns ratio sqrt(40m/10m) = 2 with k = 0.999, then a gain of 2
    let ac = run("xfmr.m4").unwrap();
    let row = ac
        .lines()
        .find(|l| l.contains("1.000000e+03"))
        .unwrap_or_else(|| panic!("{ac}"));
    let cols: Vec<f64> = row
        .split_whitespace()
        .skip(2)
        .map(|v| v.parse().unwrap())
        .collect();
    assert!((cols[0] - 1.998).abs() < 1e-3, "{row}");
    assert!((cols[1] - 3.996).abs() < 2e-3, "{row}");
}

/// `dune pic --libspice` writes the file a figure includes elsewhere.
#[test]
fn the_library_is_printed() {
    let out = Command::new(env!("CARGO_BIN_EXE_dune"))
        .args(["pic", "--libspice"])
        .output()
        .unwrap();
    assert!(out.status.success());
    assert_eq!(
        String::from_utf8(out.stdout).unwrap(),
        dune_pic::m4::LIBSPICE_M4
    );
}

/// The number after `name =` in the listing of a `.measure`.
fn measured(listing: &str, name: &str) -> f64 {
    // `name = value`, and for MAX and MIN `at= time` after it
    listing
        .lines()
        .find_map(|l| l.trim().strip_prefix(name)?.trim().strip_prefix('='))
        .and_then(|v| v.split_whitespace().next())
        .unwrap_or_else(|| panic!("no {name} in\n{listing}"))
        .parse()
        .unwrap()
}

/// Row `index` of a `.print` table: its columns after the index.
fn row(listing: &str, index: usize) -> Vec<f64> {
    listing
        .lines()
        .find_map(|l| {
            let mut cols = l.split_whitespace();
            (cols.next()? == index.to_string()).then(|| cols.map(|c| c.parse().unwrap()).collect())
        })
        .unwrap_or_else(|| panic!("no row {index} in\n{listing}"))
}

#[test]
fn a_subcircuit_takes_the_terminals_the_element_names() {
    let Some(deck) = deck("scr.m4") else { return };
    // anode, cathode, gate: the order given to spice_sub
    assert!(deck.contains("X1 A 0 Gate sp_scr\n"), "{deck}");
    assert!(deck.contains(".include libspice.sub\n"), "{deck}");
    // dune's own libspice.sub: there is none beside the figure
    let tran = run("scr.m4").unwrap();
    assert!((measured(&tran, "before") - 10.0).abs() < 1e-3, "{tran}"); // blocks
    assert!(measured(&tran, "during") < 1.0, "{tran}"); // the gate pulse fires it
    assert!(measured(&tran, "after") < 1.0, "{tran}"); // and it stays on
}

#[test]
fn a_darlington_pair_drops_two_junctions() {
    let Some(deck) = deck("darl.m4") else { return };
    assert!(deck.contains("X1 n1 In Out sp_darlington\n"), "{deck}");
    let op = run("darl.m4").unwrap();
    let drop = 5.0 - op_value(&op, "v(out)");
    assert!((1.2..1.8).contains(&drop), "{drop}\n{op}");
}

#[test]
fn an_igbt_switches_its_load() {
    let Some(deck) = deck("igbt.m4") else { return };
    assert!(deck.contains("X1 Out n1 0 sp_igbt\n"), "{deck}");
    let sweep = run("igbt.m4").unwrap();
    assert!((row(&sweep, 0)[1] - 100.0).abs() < 1e-3, "{sweep}"); // gate at 0: off
    assert!(row(&sweep, 1)[1] < 2.0, "{sweep}"); // gate at 10 V: on
}

#[test]
fn a_two_terminal_subcircuit_goes_on_from_its_far_end() {
    let Some(deck) = deck("xtal.m4") else { return };
    assert!(deck.contains("X1 n1 Out sp_xtal\n"), "{deck}");
    let ac = run("xtal.m4").unwrap();
    // series resonance at 10 MHz: 50 ohm against the 10 ohm of the arm
    assert!(row(&ac, 0)[1] < 0.05, "{ac}");
    assert!((row(&ac, 1)[1] - 50.0 / 60.0).abs() < 0.01, "{ac}");
    assert!(row(&ac, 2)[1] < 0.05, "{ac}");
}

#[test]
fn a_subcircuit_takes_parameters_after_its_name() {
    let Some(deck) = deck("pot.m4") else { return };
    assert!(deck.contains("X1 n1 0 Out sp_pot k=0.3\n"), "{deck}");
    let op = run("pot.m4").unwrap();
    assert!((op_value(&op, "v(out)") - 7.0).abs() < 1e-3, "{op}");
}

#[test]
fn a_relay_closes_its_contact() {
    let Some(deck) = deck("relay.m4") else { return };
    assert!(deck.contains("X1 n1 0 n2 Out sp_relay\n"), "{deck}");
    let op = run("relay.m4").unwrap();
    assert!((op_value(&op, "v(out)") - 12.0).abs() < 1e-2, "{op}");
}

#[test]
fn a_transmission_line_has_a_return_at_each_port() {
    let Some(deck) = deck("tline.m4") else { return };
    assert!(deck.contains("T1 In 0 Out 0 Z0=50 TD=1n\n"), "{deck}");
    let tran = run("tline.m4").unwrap();
    assert!(measured(&tran, "early").abs() < 1e-6, "{tran}"); // not there yet
    assert!((measured(&tran, "late") - 1.0).abs() < 1e-3, "{tran}"); // matched: half
}

#[test]
fn a_photovoltaic_cell_is_a_current_source_until_its_diode_conducts() {
    let Some(deck) = deck("pv.m4") else { return };
    assert!(deck.contains("X1 Out 0 sp_pv iph=1\n"), "{deck}");
    let sweep = run("pv.m4").unwrap();
    assert!((row(&sweep, 0)[1] - 0.1).abs() < 1e-3, "{sweep}"); // 1 A in 0.1 ohm
    assert!((0.7..0.9).contains(&row(&sweep, 1)[1]), "{sweep}"); // the diode
}

#[test]
fn a_suppressor_clamps_either_way() {
    let Some(deck) = deck("tvs.m4") else { return };
    assert!(deck.contains("X1 Out 0 sp_tvs bv=12\n"), "{deck}");
    let sweep = run("tvs.m4").unwrap();
    assert!((row(&sweep, 0)[1] + 12.8).abs() < 0.2, "{sweep}");
    assert!((row(&sweep, 1)[1] - 12.8).abs() < 0.2, "{sweep}");
}

#[test]
fn a_motor_settles_where_its_back_emf_meets_the_supply() {
    let Some(deck) = deck("motor.m4") else { return };
    assert!(deck.contains("X1 n1 0 sp_motor\n"), "{deck}");
    let op = run("motor.m4").unwrap();
    // 12 = i r + k w and k i = b w, with the defaults: w = 12/0.052
    assert!(
        (op_value(&op, "v(x1.w)") - 12.0 / 0.052).abs() < 1e-2,
        "{op}"
    );
}

#[test]
fn a_change_over_relay_feeds_one_load_or_the_other() {
    let Some(deck) = deck("relay2.m4") else {
        return;
    };
    assert!(deck.contains("X1 In 0 n1 Off On sp_relay2\n"), "{deck}");
    let sweep = run("relay2.m4").unwrap();
    let (rest, pulled) = (row(&sweep, 0), row(&sweep, 1));
    assert!(rest[1] < 1e-3 && (rest[2] - 12.0).abs() < 1e-2, "{sweep}");
    assert!(
        (pulled[1] - 12.0).abs() < 1e-2 && pulled[2] < 1e-3,
        "{sweep}"
    );
}

#[test]
fn an_integrator_and_an_amplifier_in_a_row() {
    let Some(deck) = deck("amp.m4") else { return };
    assert!(deck.contains("X1 n1 Mid sp_integrator k=1k\n"), "{deck}");
    assert!(deck.contains("X2 Mid Out sp_amp gain=5\n"), "{deck}");
    let tran = run("amp.m4").unwrap();
    assert!((measured(&tran, "mid") - 1.0).abs() < 1e-3, "{tran}"); // 1k x 1 V x 1 ms
    assert!((measured(&tran, "out") - 5.0).abs() < 5e-3, "{tran}");
}

#[test]
fn pins_on_the_terminals_a_block_names_and_a_drawing_that_is_no_wire() {
    // the antenna at Out is drawing only: no warning, no node, no short
    let Some(deck) = deck("map.m4") else { return };
    assert!(deck.contains("R1 n1 Out 100\nL1 Out 0 10m\n"), "{deck}");
    let tran = run("map.m4").unwrap();
    assert!((measured(&tran, "tau") - 1e-4).abs() < 2e-6, "{tran}"); // L/R

    let pass = crate::deck("pass.m4").unwrap();
    assert!(pass.contains("M1 In n1 Out Out nsw\n"), "{pass}");
    let sweep = run("pass.m4").unwrap();
    assert!(row(&sweep, 0)[1] < 1e-3, "{sweep}"); // gate low: open
    assert!((row(&sweep, 1)[1] - 1.0).abs() < 0.01, "{sweep}"); // gate high: through
}

#[test]
fn a_memristor_keeps_its_state_as_a_node() {
    let Some(deck) = deck("mem.m4") else { return };
    assert!(deck.contains("X1 n1 0 sp_memristor\n"), "{deck}");
    let tran = run("mem.m4").unwrap();
    // a half period moves the state from 0.1, the other half brings it back
    assert!((measured(&tran, "half") - 0.122).abs() < 2e-3, "{tran}");
    assert!((measured(&tran, "whole") - 0.1).abs() < 1e-3, "{tran}");
}

#[test]
fn a_breakover_diode_blocks_then_stays_on_and_a_diac_does_it_both_ways() {
    let Some(deck) = deck("sus.m4") else { return };
    assert!(deck.contains("X1 Out 0 sp_sus vbo=8\n"), "{deck}");
    let tran = run("sus.m4").unwrap();
    assert!((measured(&tran, "early") - 4.0).abs() < 1e-2, "{tran}"); // follows the ramp
    assert!((8.0..10.5).contains(&measured(&tran, "peak")), "{tran}"); // breaks over
    assert!(measured(&tran, "late") < 1.2, "{tran}"); // on

    let diac = run("diac.m4").unwrap();
    assert!((8.0..10.5).contains(&measured(&diac, "top")), "{diac}");
    assert!((-10.5..-8.0).contains(&measured(&diac, "bottom")), "{diac}");
    assert!(measured(&diac, "onp") < 1.2, "{diac}");
    assert!(measured(&diac, "onn") > -1.2, "{diac}");
}

#[test]
fn a_transmission_gate_follows_its_gate() {
    let Some(deck) = deck("tgate.m4") else { return };
    assert!(deck.contains("X1 In Out n1 n2 sp_tgate\n"), "{deck}");
    let sweep = run("tgate.m4").unwrap();
    assert!(row(&sweep, 0)[1] < 1e-3, "{sweep}"); // gate below the reference: open
    assert!((row(&sweep, 1)[1] - 1.0).abs() < 0.01, "{sweep}"); // above: through
}

#[test]
fn a_relay_with_two_contacts_closes_both() {
    let Some(deck) = deck("relay2p.m4") else {
        return;
    };
    assert!(
        deck.contains("X1 n1 0 Top A Top B sp_relay_2no\n"),
        "{deck}"
    );
    let op = run("relay2p.m4").unwrap();
    assert!((op_value(&op, "v(a)") - 12.0).abs() < 1e-2, "{op}");
    assert!((op_value(&op, "v(b)") - 12.0).abs() < 1e-2, "{op}");
}

#[test]
fn a_gyrator_inverts_the_impedance_of_its_other_port() {
    let Some(deck) = deck("gyr.m4") else { return };
    assert!(deck.contains("X1 In 0 n1 0 sp_gyrator g=1m\n"), "{deck}");
    let op = run("gyr.m4").unwrap();
    // 1/(g g 1k) = 1k against the 1k of the source
    assert!((op_value(&op, "v(in)") - 0.5).abs() < 1e-6, "{op}");
}

#[test]
fn a_unijunction_transistor_makes_a_relaxation_oscillator() {
    let Some(deck) = deck("ujt.m4") else { return };
    assert!(deck.contains("X1 Em n1 n2 sp_ujt\n"), "{deck}");
    let tran = run("ujt.m4").unwrap();
    // fires near eta 12 V plus a diode, and the capacitor is discharged
    assert!((7.0..8.5).contains(&measured(&tran, "peak")), "{tran}");
    assert!(measured(&tran, "valley") < 2.5, "{tran}");
    // R1 C1 ln((12 - valley)/(12 - peak)) = 1 ms ln(10.2/4.4)
    let period = measured(&tran, "t2") - measured(&tran, "t1");
    assert!((0.7e-3..1.0e-3).contains(&period), "{tran}");
}

#[test]
fn a_tunnel_diode_has_a_negative_resistance() {
    let Some(deck) = deck("tunnel.m4") else {
        return;
    };
    assert!(deck.contains("X1 n1 0 sp_tunnel\n"), "{deck}");
    let sweep = run("tunnel.m4").unwrap();
    let current = |i: usize| row(&sweep, i)[1].abs();
    assert!((current(1) - 1e-3).abs() < 1e-5, "{sweep}"); // the peak, at vp
    assert!(
        current(3) < current(2) && current(2) < current(1),
        "{sweep}"
    );
    assert!(current(5) < 0.2e-3, "{sweep}"); // the valley
    assert!(current(7) > current(5), "{sweep}"); // the ordinary diode
}

#[test]
fn four_bits_there_and_back_round_the_input_down() {
    let Some(deck) = deck("adcdac.m4") else {
        return;
    };
    assert!(deck.contains("X1 In Ref n1 n2 n3 n4 sp_adc4\n"), "{deck}");
    assert!(deck.contains("X2 n1 n2 n3 n4 Ref Out sp_dac4\n"), "{deck}");
    let sweep = run("adcdac.m4").unwrap();
    // a step is 8 V / 16: 0.25 V gives 0, 1.75 V gives 1.5 V, …
    for i in 0..6 {
        let [input, output] = row(&sweep, i)[..] else {
            panic!("{sweep}")
        };
        assert!((output - (input - 0.25)).abs() < 1e-3, "{sweep}");
    }
}

#[test]
fn a_subcircuit_takes_more_than_seven_pins() {
    // eight pins: a relay of two change-over contacts
    let Some(deck) = deck("relay2co.m4") else {
        return;
    };
    assert!(
        deck.contains("X1 In 0 Top OffA OnA Top OffB OnB sp_relay_2co\n"),
        "{deck}"
    );
    let sweep = run("relay2co.m4").unwrap();
    let at_rest = row(&sweep, 0);
    let on = row(&sweep, 1);
    for pole in [1, 3] {
        assert!(at_rest[pole] < 1e-3 && (at_rest[pole + 1] - 12.0).abs() < 1e-2);
        assert!(
            (on[pole] - 12.0).abs() < 1e-2 && on[pole + 1] < 1e-3,
            "{sweep}"
        );
    }

    // ten pins: eight bits, a step is 8 V / 256
    let Some(deck) = crate::deck("adcdac8.m4") else {
        return;
    };
    assert!(
        deck.contains("X1 In Ref n1 n2 n3 n4 n5 n6 n7 n8 sp_adc8\n"),
        "{deck}"
    );
    assert!(
        deck.contains("X2 n1 n2 n3 n4 n5 n6 n7 n8 Ref Out sp_dac8\n"),
        "{deck}"
    );
    let sweep = run("adcdac8.m4").unwrap();
    for i in 0..6 {
        let [input, output] = row(&sweep, i)[..] else {
            panic!("{sweep}")
        };
        let step = 8.0 / 256.0;
        assert!(
            (output - (input / step).floor() * step).abs() < 1e-3,
            "{sweep}"
        );
    }
}

#[test]
fn a_manual_contact_goes_where_its_parameter_says() {
    let Some(deck) = deck("contact.m4") else {
        return;
    };
    assert!(
        deck.contains("X1 n1 Rest Thrown sp_contact pos=1\n"),
        "{deck}"
    );
    let op = run("contact.m4").unwrap();
    assert!(op_value(&op, "v(rest)") < 1e-3, "{op}");
    assert!((op_value(&op, "v(thrown)") - 12.0).abs() < 1e-2, "{op}");
}

#[test]
fn kelvin_taps_read_the_resistor_without_its_leads() {
    let Some(deck) = deck("kelvin.m4") else {
        return;
    };
    assert!(
        deck.contains("X1 n1 0 Sa Sb sp_kelvin r=1 rlead=10m\n"),
        "{deck}"
    );
    let op = run("kelvin.m4").unwrap();
    // 1.02 V over 1 ohm and two leads of 10 mohm: 1 A, and 1 V between the taps
    let sensed = op_value(&op, "v(sa)") - op_value(&op, "v(sb)");
    assert!((sensed - 1.0).abs() < 1e-6, "{op}");
}

#[test]
fn a_feed_through_capacitor_and_a_tapped_resistor() {
    let Some(deck) = deck("ftcap.m4") else { return };
    assert!(deck.contains("X1 In Out 0 0 sp_ftcap c=1u\n"), "{deck}");
    let tran = run("ftcap.m4").unwrap();
    assert!((measured(&tran, "tau") - 1e-3).abs() < 2e-5, "{tran}"); // 1 k, 1 u

    let tap = crate::deck("tap.m4").unwrap();
    assert!(tap.contains("X1 n1 0 Out sp_pot r=10k k=0.25\n"), "{tap}");
    let op = run("tap.m4").unwrap();
    // a quarter of the way from the 8 V end
    assert!((op_value(&op, "v(out)") - 6.0).abs() < 1e-3, "{op}");
}

#[test]
fn a_nullator_and_a_norator_make_an_ideal_amplifier() {
    let Some(deck) = deck("nullor.m4") else {
        return;
    };
    // the norator is a source of large gain, the nullator makes no card
    assert!(deck.contains("E1 Out 0 0 X 1e6\n"), "{deck}");
    assert_eq!(
        deck.lines().filter(|l| !l.starts_with(['*', '.'])).count(),
        4
    );
    let op = run("nullor.m4").unwrap();
    assert!((op_value(&op, "v(out)") + 2.0).abs() < 1e-4, "{op}"); // -R2/R1
    assert!(op_value(&op, "v(x)").abs() < 1e-5, "{op}"); // the nullator's zero
}

#[test]
fn a_thyristor_written_as_a_two_terminal_element_keeps_its_gate() {
    let Some(deck) = deck("scr2.m4") else { return };
    // the same card as the three-terminal thyristor of scr.m4
    assert!(deck.contains("X1 A 0 Gate sp_scr\n"), "{deck}");
    let tran = run("scr2.m4").unwrap();
    assert!((measured(&tran, "before") - 10.0).abs() < 1e-3, "{tran}");
    assert!(measured(&tran, "after") < 1.0, "{tran}");

    // a switch with a gate on each side, fired from the anode gate
    let scs = crate::deck("scs.m4").unwrap();
    assert!(scs.contains("X1 A 0 n2 n3 sp_scs\n"), "{scs}");
    let tran = run("scs.m4").unwrap();
    assert!((measured(&tran, "before") - 10.0).abs() < 1e-2, "{tran}");
    assert!(measured(&tran, "after") < 1.0, "{tran}");
}

#[test]
fn a_contact_of_two_poles_and_a_resistor_of_two_taps() {
    let Some(deck) = deck("npdt.m4") else { return };
    assert!(
        deck.contains("X1 n1 RestA OnA n2 RestB OnB sp_contact2 pos=1\n"),
        "{deck}"
    );
    let op = run("npdt.m4").unwrap();
    assert!((op_value(&op, "v(ona)") - 12.0).abs() < 1e-2, "{op}");
    assert!((op_value(&op, "v(onb)") - 5.0).abs() < 1e-2, "{op}");
    assert!(op_value(&op, "v(resta)") < 1e-3, "{op}");
    assert!(op_value(&op, "v(restb)") < 1e-3, "{op}");

    let tap = crate::deck("tap2.m4").unwrap();
    assert!(
        tap.contains("X1 n1 0 Hi Lo sp_tap2 r=10k k1=0.25 k2=0.75\n"),
        "{tap}"
    );
    let op = run("tap2.m4").unwrap();
    assert!((op_value(&op, "v(hi)") - 6.0).abs() < 1e-3, "{op}");
    assert!((op_value(&op, "v(lo)") - 2.0).abs() < 1e-3, "{op}");
}
