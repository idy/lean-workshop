"""Asks Lean about every level and exhibit and writes data/lean.json.

    python3 scripts/lean-gen.py           # regenerate data/lean.json
    python3 scripts/lean-gen.py --check   # fail if data/lean.json is stale

Needs Python 3.11+ and elan (the toolchain comes from lean/lean-toolchain).

- Levels with holes (rules, fill, counter): every combination of hole options
  goes into one Lean file, each in its own namespace; Lean's messages are
  matched back to the combination and check by line.
- Proof levels: LW.explore (lean/LeanWorkshop/Explore.lean) applies every card
  to every state it reaches and records the goals and errors.
- Exhibits: LW.walk runs the steps and records the goals after each one.

The game ships data/lean.json and never runs Lean itself.
"""

import argparse
import concurrent.futures
import itertools
import json
import os
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tomllib

ROOT = Path(__file__).resolve().parent.parent
LEAN = ROOT / "lean"
GEN = LEAN / "gen"
OUT = ROOT / "data" / "lean.json"
MAX_DEPTH = 6
MAX_NODES = 400


def lake():
    found = shutil.which("lake") or str(Path.home() / ".elan" / "bin" / "lake")
    if not Path(found).exists():
        sys.exit("lake not found: install elan (https://github.com/leanprover/elan)")
    return found


def lean_str(s):
    return json.dumps(s, ensure_ascii=False)


def fill(text, choice, holes):
    for i, h in enumerate(holes):
        text = text.replace("{%d}" % i, h["options"][choice[i]])
    return text


def prelude(snippets, uses):
    return "\n".join(snippets[u].strip("\n") for u in uses)


def run_lean(path):
    """Lean's messages for `path` as dicts (severity, line, text)."""
    proc = subprocess.run(
        [lake(), "env", "lean", "-DmaxErrors=1000000", "--json", str(path)],
        cwd=LEAN,
        capture_output=True,
        text=True,
        encoding="utf-8",
    )
    msgs = []
    for line in proc.stdout.splitlines():
        line = line.strip()
        if not line.startswith("{"):
            continue
        m = json.loads(line)
        text = m.get("data")
        if not isinstance(text, str):
            text = json.dumps(text, ensure_ascii=False)
        if "maximum number of errors" in text:
            raise RuntimeError(f"lean stopped early on {path}: {text}")
        msgs.append({"severity": m.get("severity"), "line": m["pos"]["line"], "text": text.rstrip()})
    if proc.returncode != 0 and not any(m["severity"] == "error" for m in msgs):
        raise RuntimeError(f"lean failed on {path}:\n{proc.stderr}{proc.stdout}")
    return msgs


def clean(text):
    return re.sub(r"\bLW_V\d+\.", "", text)


def variants_level(level, snippets):
    holes = level["holes"]
    sizes = [len(h["options"]) for h in holes]
    # Index order: hole 0 changes fastest.
    combos = [tuple(reversed(c)) for c in itertools.product(*[range(n) for n in reversed(sizes)])]
    lines = []
    spans = []  # (first line, last line, variant, part) where part is "code" or a check index

    def emit(block, variant, part):
        start = len(lines) + 1
        lines.extend(block.split("\n"))
        spans.append((start, len(lines), variant, part))

    pre = prelude(snippets, level.get("uses", []))
    if pre:
        lines.extend(pre.split("\n"))
    for v, choice in enumerate(combos):
        lines.append(f"namespace LW_V{v}")
        code = fill(level["code"], choice, holes).strip("\n")
        if code:
            emit(code, v, "code")
        for k, check in enumerate(level["checks"]):
            stmt = fill(check["lean"], choice, holes)
            emit(f"theorem lw_check_{k} : {stmt} := by\n  {check['by']}", v, k)
        lines.append(f"end LW_V{v}")
    path = GEN / f"{level['id']}.lean"
    path.write_text("\n".join(lines) + "\n", encoding="utf-8")
    msgs = run_lean(path)
    out = [{"code": [], "checks": [None] * len(level["checks"])} for _ in combos]
    for m in msgs:
        if m["severity"] != "error":
            continue
        hit = next((s for s in spans if s[0] <= m["line"] <= s[1]), None)
        if hit is None:
            raise RuntimeError(f"{level['id']}: error outside any variant at line {m['line']}: {m['text']}")
        _, _, v, part = hit
        text = clean(m["text"])
        if part == "code":
            out[v]["code"].append(text)
        elif out[v]["checks"][part] is None:
            out[v]["checks"][part] = text
    if not any(not o["code"] and all(c is None for c in o["checks"]) for o in out):
        raise RuntimeError(f"{level['id']}: no combination passes every check")
    return {"kind": "variants", "sizes": sizes, "variants": out}


def proof_level(level, snippets):
    out_path = GEN / f"{level['id']}.json"
    cards = "#[" + ", ".join(lean_str(c) for c in level["cards"]) + "]"
    src = "\n".join(
        [
            "import LeanWorkshop.Explore",
            prelude(snippets, level.get("uses", [])),
            f"#eval LW.explore {lean_str(str(out_path))} {lean_str(level['stmt'])} {level['intros']} {cards} "
            f"{level.get('depth', MAX_DEPTH)} {MAX_NODES}",
        ]
    )
    path = GEN / f"{level['id']}.lean"
    path.write_text(src + "\n", encoding="utf-8")
    msgs = run_lean(path)
    errors = [m for m in msgs if m["severity"] == "error"]
    if errors:
        raise RuntimeError(f"{level['id']}: " + "\n".join(m["text"] for m in errors))
    graph = json.loads(out_path.read_text(encoding="utf-8"))
    if graph["truncated"]:
        raise RuntimeError(f"{level['id']}: more than {MAX_NODES} states; use fewer cards")
    if not any(not n["goals"] for n in graph["nodes"]):
        raise RuntimeError(f"{level['id']}: the cards cannot finish the proof")
    return {"kind": "graph", "nodes": graph["nodes"]}


def exhibit(ex, snippets):
    out_path = GEN / f"museum-{ex['id']}.json"
    steps = "#[" + ", ".join(lean_str(s["tac"]) for s in ex["steps"]) + "]"
    src = ["import LeanWorkshop.Explore", prelude(snippets, ex.get("uses", []))]
    if "core" in ex:
        src.append(f"#check @{ex['core']}")
    src.append(f"#eval LW.walk {lean_str(str(out_path))} {lean_str(ex['stmt'])} {ex['intros']} {steps}")
    path = GEN / f"museum-{ex['id']}.lean"
    path.write_text("\n".join(src) + "\n", encoding="utf-8")
    msgs = run_lean(path)
    errors = [m for m in msgs if m["severity"] == "error"]
    if errors:
        raise RuntimeError(f"exhibit {ex['id']}: " + "\n".join(m["text"] for m in errors))
    return {"states": json.loads(out_path.read_text(encoding="utf-8"))}


def toolchain_version():
    out = subprocess.run([lake(), "env", "lean", "--version"], cwd=LEAN, capture_output=True, text=True).stdout
    m = re.search(r"version (\S+?)[,\s]", out)
    return m.group(1) if m else out.strip()


def generate():
    journey = tomllib.loads((ROOT / "content" / "journey.toml").read_text(encoding="utf-8"))
    museum = tomllib.loads((ROOT / "content" / "museum.toml").read_text(encoding="utf-8"))
    GEN.mkdir(exist_ok=True)
    subprocess.run([lake(), "build", "-q"], cwd=LEAN, check=True)
    jobs = {}
    with concurrent.futures.ThreadPoolExecutor(max_workers=os.cpu_count() or 4) as pool:
        for level in journey["levels"]:
            if level["kind"] == "proof":
                jobs[("levels", level["id"])] = pool.submit(proof_level, level, journey["snippets"])
            else:
                jobs[("levels", level["id"])] = pool.submit(variants_level, level, journey["snippets"])
        for ex in museum["exhibits"]:
            jobs[("exhibits", ex["id"])] = pool.submit(exhibit, ex, museum["snippets"])
        data = {"lean": toolchain_version(), "levels": {}, "exhibits": {}}
        failed = []
        for (group, key), job in jobs.items():
            try:
                data[group][key] = job.result()
            except Exception as e:  # report every failure, not just the first
                failed.append(str(e))
    if failed:
        sys.exit("\n\n".join(failed))
    return data


def dump(data):
    return json.dumps(data, ensure_ascii=False, sort_keys=True, indent=1) + "\n"


def main():
    ap = argparse.ArgumentParser(description=__doc__.split("\n\n")[0])
    ap.add_argument("--check", action="store_true", help="fail if data/lean.json differs from Lean's answers")
    args = ap.parse_args()
    text = dump(generate())
    if args.check:
        old = OUT.read_text(encoding="utf-8") if OUT.exists() else ""
        if old != text:
            sys.exit("data/lean.json is stale: run python3 scripts/lean-gen.py")
        print("data/lean.json matches Lean")
        return
    OUT.parent.mkdir(exist_ok=True)
    OUT.write_text(text, encoding="utf-8", newline="\n")
    print(f"wrote {OUT.relative_to(ROOT)}")


if __name__ == "__main__":
    main()
