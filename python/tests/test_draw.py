"""``spice.pic.draw``: a deck written as a figure that extracts back to it."""

from __future__ import annotations

from pathlib import Path

import pytest

import spice
from spice.pic import DrawError, Drawn

RC = "rc\nV1 in 0 DC 5\nR1 in out 1k\nC1 out 0 1u\n.op\n.end\n"
CORPUS = Path(__file__).resolve().parents[2] / "corpus"


def test_a_deck_becomes_a_figure_that_runs_as_the_deck() -> None:
    d = spice.pic.draw(RC)
    assert isinstance(d, Drawn)
    assert d.layout == "wired"
    assert d.subckts is None and d.includes == {}
    assert "R1: resistor(" in d.pic
    ex = d.extract()
    assert not ex.diagnostics
    assert float(spice.simulate(ex)[0].column("v(out)")[0]) == pytest.approx(5.0)
    assert spice.pic.render(d.pic).startswith("<svg")


def test_layouts() -> None:
    assert spice.pic.draw(RC, layout="grid").layout == "grid"
    assert spice.pic.draw(RC, layout="grid", columns=1).layout == "grid"
    with pytest.raises(ValueError, match="layout"):
        spice.pic.draw(RC, layout="round")  # type: ignore[arg-type]
    with pytest.raises(ValueError, match="columns"):
        spice.pic.draw(RC, columns=0)


def test_cards_a_figure_cannot_carry_are_named() -> None:
    with pytest.raises(DrawError) as info:
        spice.pic.draw("t\nU1 a 0 V=1\nR1 a 0 1k\n.end\n")
    err = info.value
    assert err.kind == "draw"
    assert [c.line for c in err.cards] == [2]
    assert "line 2" in str(err)


def test_subcircuits_come_apart_and_the_figure_still_runs() -> None:
    deck = (
        "t\n.subckt half a b\nR1 a b 1k\n.ends\n"
        "V1 1 0 2\nX1 1 2 half\nR2 2 0 1k\n.op\n.end\n"
    )
    d = spice.pic.draw(deck, subckt_file="parts.sub")
    assert d.subckts is not None and ".subckt half" in d.subckts
    assert d.includes == {"parts.sub": d.subckts}
    assert ".include parts.sub" in d.pic
    assert float(spice.simulate(d.extract())[0].column("v(n2)")[0]) == pytest.approx(1.0)


def test_a_deck_file_and_its_includes() -> None:
    d = spice.pic.draw(CORPUS / "basic" / "bridge.cir")
    assert d.layout == "wired"
    assert "D1: diode(" in d.pic
    with pytest.raises(FileNotFoundError):
        spice.pic.draw(Path("no-such-deck.cir"))

    deck = "t\n.include m.lib\nV1 a 0 1\nD1 a 0 dm\n.op\n.end\n"
    with pytest.raises(DrawError):
        spice.pic.draw(deck)
    assert ".include m.lib" in spice.pic.draw(deck, includes={"m.lib": ".model dm d\n"}).pic
