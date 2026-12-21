// dune-sim — the Dune SPICE3 simulator in WebAssembly.
//
// Browser:  await ready();                        // wasm fetched next to the module
// Vite:     await ready(wasmUrl);                 // import wasmUrl from '…/pkg/dune_wasm_bg.wasm?url'
// Node:     await ready(fs.readFileSync(url));     // pass the .wasm bytes
// Math:     await ready(mathWasm, { math: true }); // `$…$` labels typeset (texlabels)
//
// Every call runs to completion on the calling thread: run it in a Web
// Worker you can terminate (a runaway deck cannot be interrupted from
// inside the wasm).
let initPromise = null;
let initMath = null; // whether the pending/done init is the math build
let wasm = null;

/**
 * Initialize the WebAssembly module (idempotent; concurrent calls share
 * one init). A failed init (bad bytes, fetch error) clears the slot so
 * `ready()` can be retried.
 *
 * `{ math: true }` loads the math build instead (`pkg/dune_wasm_math_bg.wasm`,
 * about twice the size): the one that typesets `$…$` labels when a figure
 * call is given `texlabels: true`. One build per page: a second `ready()`
 * asking for the other one rejects.
 */
export function ready(wasmInput, opts = {}) {
  const math = !!opts.math;
  if (initPromise) {
    if (initMath !== math) {
      return Promise.reject(
        new Error(`dune-sim: already initialized with the ${initMath ? 'math' : 'lean'} build`),
      );
    }
    return initPromise;
  }
  const attempt = (math ? import('./pkg/dune_wasm_math.js') : import('./pkg/dune_wasm.js'))
    .then((glue) =>
      glue
        .default(wasmInput === undefined ? undefined : { module_or_path: wasmInput })
        .then(() => {
          wasm = glue;
        }),
    )
    .catch((e) => {
      if (initPromise === attempt) {
        initPromise = null;
        initMath = null;
      }
      throw e;
    });
  initPromise = attempt;
  initMath = math;
  return initPromise;
}

/**
 * Whether the loaded build typesets `$…$` labels: true after
 * `ready(input, { math: true })`. The `texlabels` option of the figure
 * calls draws the labels as written in the other build.
 */
export function hasMath() {
  ensure();
  return wasm.has_math();
}

function ensure() {
  if (!wasm) throw new Error('dune-sim: call `await ready()` first');
}

/**
 * Run a SPICE3 deck; returns `{ plots, measurements, fourier, notes,
 * diagnostics, pss }`. `measurements` holds the deck's `.measure` results,
 * one row per card and plot: `{ name, analysis, plot, value, details, error? }`
 * (`value` is `null` and `error` is set when the measurement failed).
 * `fourier` holds the deck's `.four` results, one row per harmonic of each
 * vector: `{ card, vector, harmonic, frequency, magnitude, phase,
 * norm_magnitude, norm_phase, thd, gridsize, polydegree, nperiods, error? }`
 * (a vector without a table is one row of `null`s with `error`). Throws a
 * `SimError`.
 */
export function simulate(netlist, opts) {
  ensure();
  return wasm.simulate(netlist, opts);
}

/**
 * Run a SPICE3 deck like `simulate`, but each plot's `columns` is an Array of
 * `Float64Array`s (interleaved re,im in complex plots; NaN/±inf kept). The
 * arrays own their buffers (copies, not views of wasm memory): list
 * `plot.columns.map((c) => c.buffer)` as transferables to `postMessage`.
 */
export function simulateTyped(netlist, opts) {
  ensure();
  return wasm.simulate_typed(netlist, opts);
}

/**
 * The pic prelude. Superseded by `renderPic`; kept for embedders that render
 * `prelude() + "\n" + src` with their own rpic (blanking `.`-lines before rpic 0.13).
 */
export function prelude() {
  ensure();
  return wasm.prelude();
}

/**
 * `libspice.m4`: the m4 file a Circuit_macros figure includes to say which
 * of its elements are SPICE elements. Give it to your m4 as that file.
 */
export function libspiceM4() {
  ensure();
  return wasm.libspice_m4();
}

/**
 * `libspice.sub`: the subcircuits a figure reads with `.include
 * libspice.sub`. A deck finds it by that name without being given it.
 */
export function libspiceSub() {
  ensure();
  return wasm.libspice_sub();
}

/**
 * Draw a SPICE deck as a pic figure marked `spice = 1`, which `extractPic`
 * reads back as the same circuit: `{ pic, layout, subckts, subcktFile,
 * warnings }`.
 */
export function drawDeck(deck, opts) {
  ensure();
  return wasm.draw_deck(deck, opts);
}

/** Extract the deck of a `spice = 1` pic figure: `{ netlist, diagnostics, map }`. */
export function extractPic(src, opts) {
  ensure();
  return wasm.extract_pic(src, opts);
}

/** Extract a figure's deck and run it: `simulate`'s result plus `pic`. */
export function simulatePic(src, opts) {
  ensure();
  return wasm.simulate_pic(src, opts);
}

/** `simulatePic` with typed-array `columns`, as in `simulateTyped`. */
export function simulatePicTyped(src, opts) {
  ensure();
  return wasm.simulate_pic_typed(src, opts);
}

/**
 * SVG of the figure, compiled with the dune prelude by dune's own rpic — the
 * same compile the overlay map indexes, so `<g id="sN">` lines up with
 * `extractPic(src).map` regardless of the embedder's rpic version. Supersedes
 * rendering `prelude() + src` yourself. No `spice = 1` needed. Throws kind
 * `pic` (one `compile` diagnostic) when rpic rejects the figure.
 */
export function renderPic(src, opts) {
  ensure();
  return wasm.render_pic(src, opts);
}

/**
 * A live circuit for interactive re-solves (sliders): the deck (or figure) is
 * parsed, extracted and elaborated once; `alter` changes an element value and
 * `run`/`runTyped` re-simulate every analysis card. With `warmStart` off (the
 * default) a run returns exactly what `simulate`/`simulateTyped` return for
 * the altered deck. Call `free()` (or use `using`) when done: the circuit
 * lives in wasm memory.
 */
export class Session {
  #inner;

  /** @internal — use `Session.fromDeck` / `Session.fromPic`. */
  constructor(inner) {
    this.#inner = inner;
  }

  /** Open a SPICE3 deck (`opts` as `simulate`'s). Throws a `SimError`. */
  static fromDeck(netlist, opts) {
    ensure();
    return new Session(wasm.Session.fromDeck(netlist, opts));
  }

  /** Open an rpic figure (`opts` as `simulatePic`'s); refdes are the figure's. */
  static fromPic(src, opts) {
    ensure();
    return new Session(wasm.Session.fromPic(src, opts));
  }

  /**
   * `alter(refdes, value)` sets the element's principal value (R, C, L, a
   * source's DC level, a controlled source's gain); `alter(refdes, param,
   * value)` a named one (`w`, `l`, `temp`, `acmag`, `acphase`, `ic`, `area`,
   * or `pulse`/`sin`/`exp`/`pwl`/`sffm` with an array of the card's
   * arguments). Throws a `SimError` of kind `alter`. Returns `this`.
   */
  alter(refdes, param, value) {
    if (value === undefined) {
      value = param;
      param = '';
    }
    this.#inner.alter(refdes, param, value);
    return this;
  }

  /** Current value of a parameter: a number, a `Float64Array`, or `null`. */
  param(refdes, param = '') {
    return this.#inner.param(refdes, param);
  }

  /** The parameter names `alter` accepts for `refdes`. */
  alterable(refdes) {
    return this.#inner.alterable(refdes);
  }

  /** Circuit temperature, °C (`.options temp`). */
  get temp() {
    return this.#inner.temp();
  }

  set temp(celsius) {
    this.#inner.setTemp(celsius);
  }

  /**
   * Engine options applied after the deck's `.options` (`SimOptions.options`):
   * a plain object, `{}` when none. Assigning replaces them for the next runs
   * without reopening (`null`/`{}` restore the deck's); invalid entries are
   * warnings in each run's `diagnostics`. Throws kind `options` for a
   * non-object.
   */
  get options() {
    return this.#inner.options();
  }

  set options(options) {
    this.#inner.setOptions(options);
  }

  /**
   * `SimOptions.tmaxDivisor`: every `.tran` runs with its maximum step divided
   * by it (`undefined` when unset). Assigning a finite number >= 1 sets it,
   * `null`/`undefined` clears it; anything else throws kind `options`.
   */
  get tmaxDivisor() {
    return this.#inner.tmaxDivisor();
  }

  set tmaxDivisor(d) {
    this.#inner.setTmaxDivisor(d ?? undefined);
  }

  /**
   * Continue each operating point from the previous run's (off by default).
   * Faster for nonlinear circuits; results then match a fresh run to the
   * Newton tolerances instead of bit for bit.
   */
  get warmStart() {
    return this.#inner.warmStart();
  }

  set warmStart(on) {
    this.#inner.setWarmStart(!!on);
  }

  /** `{ hits, misses }` of the warm start. */
  get warmStats() {
    return this.#inner.warmStats();
  }

  /** The extraction (`{ netlist, diagnostics, map }`) of a figure session. */
  get pic() {
    return this.#inner.pic();
  }

  /**
   * Re-run every analysis card: `simulate`'s result for the current circuit,
   * the deck's `.measure` and `.four` cards re-evaluated (`measurements`,
   * `fourier`).
   */
  run() {
    return this.#inner.run();
  }

  /** `run` with typed-array columns, as `simulateTyped`. */
  runTyped() {
    return this.#inner.runTyped();
  }

  /** Release the wasm-side circuit; the session is unusable afterwards. */
  free() {
    this.#inner?.free();
    this.#inner = undefined;
  }

  [Symbol.dispose]() {
    this.free();
  }
}
