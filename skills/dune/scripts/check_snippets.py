#!/usr/bin/env python3
"""Run every example of the skill with the real dune and report the ones that fail.

    python3 scripts/check_snippets.py

Fenced blocks are run by their language: ```spice with `dune -b`, ```pic with
`dune pic --run`, ```m4 with `dune pic --m4 -I $CM svg.m4 --run` (skipped, and said
so, when Circuit_macros is not found: set CM), ```python with the interpreter in
DUNE_PYTHON or this one, when it can `import spice` (skipped otherwise). A fence
marked `skip` (```python skip) is left alone. A run fails on a non-zero exit, on an
`error:` line and on a `.measure` that found nothing.
"""
import os, pathlib, re, subprocess, sys, tempfile

here = pathlib.Path(__file__).resolve().parent.parent
docs = [here / "SKILL.md"] + sorted((here / "references").glob("*.md"))
fence = re.compile(r"^```(spice|pic|m4|python)([^\n]*)\n(.*?)^```", re.M | re.S)

cm = os.environ.get("CM", "")
if not cm:
    for cand in ("/usr/local/texlive/2025/texmf-dist/doc/latex/circuit-macros",
                 "/usr/share/texlive/texmf-dist/doc/latex/circuit-macros",
                 "/usr/share/doc/texlive-doc/latex/circuit-macros"):
        if pathlib.Path(cand, "svg.m4").exists():
            cm = cand
            break
py = os.environ.get("DUNE_PYTHON", sys.executable)
has_spice = subprocess.run([py, "-c", "import spice"], capture_output=True).returncode == 0

ok = bad = skipped = 0
for doc in docs:
    for n, m in enumerate(fence.finditer(doc.read_text()), 1):
        lang, opts, body = m.group(1), m.group(2).split(), m.group(3)
        name = f"{doc.stem}-{n:02d} ({lang})"
        if "skip" in opts:
            continue
        with tempfile.TemporaryDirectory() as td:
            ext = {"spice": "cir", "pic": "pic", "m4": "m4", "python": "py"}[lang]
            src = pathlib.Path(td) / f"snippet.{ext}"
            src.write_text(body)
            if lang == "spice":
                cmd = ["dune", "-b", str(src)]
            elif lang == "pic":
                cmd = ["dune", "pic", "--run", str(src)]
            elif lang == "m4":
                if not cm:
                    skipped += 1; print(f"skip {name}: Circuit_macros not found (set CM)"); continue
                cmd = ["dune", "pic", "--m4", "-I", cm, "svg.m4", "--run", str(src)]
            else:
                if not has_spice:
                    skipped += 1; print(f"skip {name}: `import spice` fails in {py}"); continue
                cmd = [py, str(src)]
            r = subprocess.run(cmd, capture_output=True, text=True, cwd=td)
            out = r.stdout + r.stderr
            if r.returncode != 0 or re.search(r"\berror:|failed!", out):
                bad += 1
                print(f"FAIL {name}:\n" + "\n".join("    " + l for l in out.strip().splitlines()[-8:]))
                continue
            for line in out.splitlines():
                if "warning:" in line:
                    print(f"warn {name}: {line.strip()}")
            ok += 1
print(f"{ok} ok, {bad} failed, {skipped} skipped")
sys.exit(1 if bad else 0)
