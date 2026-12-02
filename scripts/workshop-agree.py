"""Compares the Workshop's mini checker with real Lean.

    python3 scripts/workshop-agree.py [N]

Has the game write N random projects (LW_AGREEMENT), compiles each proof and
counterexample with Lean, and fails on any project where Lean and the checker
disagree. Needs Python 3.11+, cargo and elan.
"""

import importlib.util
import json
import os
from pathlib import Path
import subprocess
import sys

ROOT = Path(__file__).resolve().parent.parent
_spec = importlib.util.spec_from_file_location("lean_gen", ROOT / "scripts" / "lean-gen.py")
lean_gen = importlib.util.module_from_spec(_spec)
_spec.loader.exec_module(lean_gen)


def main():
    n = sys.argv[1] if len(sys.argv) > 1 else "300"
    gen = ROOT / "lean" / "gen"
    gen.mkdir(exist_ok=True)
    cases_path = gen / "agreement.json"
    subprocess.run(
        ["cargo", "run", "--locked", "-q"],
        cwd=ROOT,
        check=True,
        env={**os.environ, "LW_AGREEMENT": str(cases_path), "LW_AGREEMENT_N": n},
    )
    cases = json.loads(cases_path.read_text(encoding="utf-8"))
    # One file: every proof and counterexample in its own namespace, tracked by line.
    lines, spans = [], []
    for i, c in enumerate(cases):
        for part in ("proof", "counter"):
            if c[part] is None:
                continue
            start = len(lines) + 1
            lines.extend(c[part].rstrip("\n").split("\n"))
            spans.append((start, len(lines), i, part))
    path = gen / "agreement.lean"
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    msgs = lean_gen.run_lean(path)
    failed = {
        (i, part)
        for m in msgs
        if m["severity"] == "error"
        for (a, b, i, part) in spans
        if a <= m["line"] <= b
    }
    bad = []
    for i, c in enumerate(cases):
        lean_proved = (i, "proof") not in failed
        if lean_proved != c["proved"]:
            bad.append(f"case {i}: checker says proved={c['proved']}, Lean says {lean_proved}\n{c['proof']}")
        if c["counter"] is not None and (i, "counter") in failed:
            bad.append(f"case {i}: Lean rejects the counterexample\n{c['counter']}")
    if bad:
        sys.exit("\n\n".join(bad))
    proved = sum(c["proved"] for c in cases)
    counters = sum(c["counter"] is not None for c in cases)
    print(f"Lean agrees with the checker on {len(cases)} projects ({proved} proved, {counters} counterexamples)")


if __name__ == "__main__":
    main()
