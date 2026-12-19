// The math build: `$…$` labels are typeset when a call asks `texlabels`.
import assert from 'node:assert/strict';
import { readFileSync } from 'node:fs';
import { extractPic, hasMath, ready, renderPic, simulatePic } from '../index.js';

const wasm = readFileSync(new URL('../pkg/dune_wasm_math_bg.wasm', import.meta.url));
await ready(wasm, { math: true });
assert.equal(hasMath(), true, 'the math build says so');
await assert.rejects(() => ready(wasm), /already initialized/, 'one build per process');

const fig = `.PS
spice = 1
Vin: (0,1.5); Vout: (2.5,1.5)
V1: vsource(Vin, (0,0), DC 5)
R1: resistor(Vin, Vout, 1k)
R2: resistor(Vout, (2.5,0), 1k)
line from V1.N to R2.N
ground((1.25,0))
"$v_s$" at V1.c + (-0.35,0)
"$R_1$" above at R1.c + (0,0.15)
.op
.PE
`;

// Without the option the labels are text, dollars and all.
const plain = renderPic(fig);
assert.match(plain, /\$R_1\$/, 'labels as written without texlabels');

// With it they are glyph outlines: no dollar is left in the drawing.
const set = renderPic(fig, { texlabels: true });
assert.doesNotMatch(set, /\$/, 'no dollar left in the typeset drawing');
assert.notEqual(set, plain);

// Extraction and the run take the same option, and the map still names
// the groups of the drawing asked for the same way.
const ex = extractPic(fig, { texlabels: true });
assert.equal(ex.diagnostics.filter((d) => d.severity === 'error').length, 0);
for (const e of ex.map.elements) {
  for (let n = e.shapes.start; n < e.shapes.end; n++) assert.ok(set.includes(`id="s${n}"`), `s${n}`);
}
// The canvas of the map is that of the typeset drawing, not of the plain one.
{
  const h = Number(set.match(/ height="([0-9.]+)"/)[1]);
  assert.ok(Math.abs(h - ex.map.canvas.h * 96) < 1e-3, 'the map fits the typeset drawing');
  const h0 = Number(plain.match(/ height="([0-9.]+)"/)[1]);
  assert.ok(Math.abs(extractPic(fig).map.canvas.h * 96 - h0) < 1e-3, 'and the plain map the plain drawing');
}
const run = simulatePic(fig, { texlabels: true });
const v = run.plots[0];
assert.ok(v.variables.length > 0);
console.log('dune-sim math smoke: ok');
