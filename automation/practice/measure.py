#!/usr/bin/env python3
"""Measures the tasks a real model writes with the practice prompt in the tree (D-132 e).

    measure.py run DIR [choice]   write DIR/runs.jsonl: every topic, two models, a second check
                            for half, single choice asked for in the other half (or only that)
    measure.py solve DIR    a stronger model answers every question without seeing the keys
    measure.py report DIR   the numbers, and every key the solver disagrees with

Uses the subscription of the installed `claude`. The topics are made up (topics.py).
"""

import json
import os
import re
import statistics
import subprocess
import sys
import tempfile
import unicodedata
from concurrent.futures import ThreadPoolExecutor
from pathlib import Path

from topics import TOPICS

ROOT = Path(__file__).resolve().parents[2]
EXAMPLE = os.environ.get("PRACTICE_BIN") or ROOT / "target/debug/examples/measure_practice"
MODELS = ["haiku", "sonnet"]
SECOND = range(0, len(TOPICS), 2)
# Models rarely choose single choice by themselves; here the learner asks for it.
CHOICE = range(1, len(TOPICS), 2)
CHOICE_TURN = {
    "ru": "Проверь меня тремя вопросами с выбором одного ответа из четырёх.",
    "en": "Test me with three single-choice questions with four options each.",
    "de": "Prüfe mich mit drei Fragen zum Ankreuzen, je vier Antworten, eine richtig.",
    "es": "Ponme tres preguntas de opción única con cuatro opciones cada una.",
    "pt-BR": "Me teste com três perguntas de escolha única com quatro opções cada.",
}
SOLVER = "opus"
BATCH = 40


def ask_tasks(lines, out):
    text = "".join(json.dumps(line, ensure_ascii=False) + "\n" for line in lines)
    done = subprocess.run([EXAMPLE], input=text, capture_output=True, text=True, check=True)
    sys.stderr.write(done.stderr)
    with out.open("a") as f:
        f.write(done.stdout)
    return [json.loads(line) for line in done.stdout.splitlines()]


def prompts_of(run):
    tasks = (run.get("pack") or {}).get("tasks", [])
    explains = [s["prompt"] for s in run.get("steps") or [] if s["kind"] == "explain"]
    return [t["prompt"] for t in tasks] + explains


def run(folder, part="all"):
    out = folder / "runs.jsonl"
    if out.exists():
        sys.exit(f"{out} is there already: name a new folder")
    folder.mkdir(parents=True, exist_ok=True)

    def line(i, model, nth, earlier):
        lang, title, turns, missed = TOPICS[i]
        if nth == 3:
            turns = [*turns, ("learner", CHOICE_TURN[lang])]
        note = [dict(zip(("name", "question", "answer"), missed))] if missed else []
        return {"id": f"t{i}.{model}.{nth}", "model": model, "title": title, "turns": turns,
                "count": 3, "missed": note, "earlier": earlier}

    if part in ("all", "choice"):
        ask_tasks([line(i, m, 3, []) for i in CHOICE for m in MODELS], out)
    if part == "choice":
        return
    first = ask_tasks([line(i, m, 1, []) for i in range(len(TOPICS)) for m in MODELS], out)
    seen = {r["id"]: prompts_of(r) for r in first}
    ask_tasks([line(i, m, 2, seen.get(f"t{i}.{m}.1", [])) for i in SECOND for m in MODELS], out)


def load(folder):
    return [json.loads(line) for line in (folder / "runs.jsonl").read_text().splitlines()]


def questions(runs):
    """Every core question, with its variants: (name, prompt, answer)."""
    for r in runs:
        for t in (r.get("pack") or {}).get("tasks", []):
            for n, v in enumerate([t, *t.get("variants", [])]):
                yield f"{r['id']}/{t['id']}/{n}", v["prompt"], v["answer"]


def bare(answer):
    """The answer without its key."""
    keep = {k: answer[k] for k in ("kind", "options", "items", "say", "unit", "lang") if k in answer}
    if answer["kind"] == "expression":
        keep["variables"] = list(answer["vars"])
    return keep


SOLVE = """You answer test questions. Each has "n", "prompt" and "answer", which says the form:
text: the word or phrase that "say" asks for; numeric, integer: a number; boolean: true or false;
choice: one option key; multi_select: a list of option keys; sequence: all item keys in order;
expression: a formula in the listed variables with * for products. Work each one out carefully.
Reply with one JSON object and nothing else: {"<n>": answer, ...}. If a question has no right
answer or more than one, or cannot be answered from its own text, give {"problem": "why"}."""


def ask(system, user, model=SOLVER):
    with tempfile.TemporaryDirectory() as empty:
        done = subprocess.run(
            ["claude", "-p", "--model", model, "--tools", "", "--setting-sources", "",
             "--strict-mcp-config", "--no-session-persistence", "--system-prompt", system],
            input=user, capture_output=True, text=True, cwd=empty)
    found = re.search(r"\{.*\}", done.stdout, re.S)
    if done.returncode or not found:
        sys.exit(f"the solver failed: {done.stdout[:300]} {done.stderr[:300]}")
    return json.loads(found[0])


def solve(folder):
    todo = list(questions(load(folder)))

    def batch(start):
        part = todo[start:start + BATCH]
        rows = [{"n": start + k, "prompt": p, "answer": bare(a)} for k, (_, p, a) in enumerate(part)]
        return ask(SOLVE, json.dumps(rows, ensure_ascii=False))

    with ThreadPoolExecutor(4) as pool:
        parts = list(pool.map(batch, range(0, len(todo), BATCH)))
    said = {todo[int(n)][0]: a for part in parts for n, a in part.items()}
    (folder / "solved.json").write_text(json.dumps(said, ensure_ascii=False, indent=1))


def plain(s):
    s = unicodedata.normalize("NFKC", str(s)).casefold().strip(" .!?\"'«»„“”")
    return " ".join(s.split())


def agrees(said, answer):
    kind = answer["kind"]
    try:
        if isinstance(said, dict):
            return False
        if kind == "text":
            return plain(said) in {plain(a) for a in answer["accept"]}
        if kind in ("numeric", "integer"):
            slack = max(answer.get("abs_tol", 0), answer.get("rel_tol", 0) * abs(answer["value"]))
            return abs(float(said) - answer["value"]) <= max(slack, 0.006 * abs(answer["value"]), 1e-9)
        if kind == "boolean":
            return said == answer["value"]
        if kind == "choice":
            return said == answer["correct"]
        if kind == "multi_select":
            return sorted(said) == sorted(answer["correct"])
        if kind == "sequence":
            return said == answer["order"]
        return plain(said).replace(" ", "") == plain(answer["expr"]).replace(" ", "")
    except (TypeError, ValueError):
        return False


def words(s):
    return re.findall(r"\w+", plain(s))


def same_question(a, b):
    """The rule of the app (checks.rs): equal words, or 85 % of them in a longer question."""
    a, b = words(a), words(b)
    if a == b:
        return True
    if [w for w in a if w.isdigit()] != [w for w in b if w.isdigit()] or min(len(a), len(b)) < 6:
        return False
    return len(set(a) & set(b)) / len(set(a) | set(b)) >= 0.85


def share(n, of):
    return f"{n}/{of} ({100 * n / of:.0f} %)" if of else "0/0"


def report(folder):
    everything = load(folder)
    said = json.loads((folder / "solved.json").read_text())
    earlier = {r["id"]: prompts_of(r) for r in everything}
    for model in [*MODELS, None]:
        runs = [r for r in everything if model in (None, r["model"])]
        good = [r for r in runs if r["code"] == "valid"]
        asked = list(questions(runs))
        choices = [a for _, _, a in asked if a["kind"] == "choice"]
        places, longest, stands_out, wrong, reasons = {}, 0, 0, 0, 0
        for a in choices:
            texts = [o["text"] for o in a["options"]]
            at = [o["key"] for o in a["options"]].index(a["correct"])
            places[at + 1] = places.get(at + 1, 0) + 1
            rest = max(len(t) for i, t in enumerate(texts) if i != at)
            longest += len(texts[at]) > rest
            stands_out += len(texts[at]) >= 1.5 * rest and len(texts[at]) - rest >= 15
        for r in runs:
            for t in (r.get("pack") or {}).get("tasks", []):
                for v in [t, *t.get("variants", [])]:
                    if v["answer"]["kind"] == "choice":
                        named = {x for m in v.get("misconceptions", []) for x in m["answers"]}
                        others = {o["key"] for o in v["answer"]["options"]} - {v["answer"]["correct"]}
                        wrong += len(others)
                        reasons += len(others & named)
        leaks = [n for n, p, a in asked if a["kind"] == "text" and any(
            len(plain(w)) >= 3 and re.search(rf"\b{re.escape(plain(w))}\b", plain(p)) for w in a["accept"])]
        second = [r for r in runs if r["id"].endswith(".2")]
        fresh = [p for r in second for p in prompts_of(r)]
        again = sum(any(same_question(p, q) for q in earlier.get(r["id"][:-1] + "1", []))
                    for r in second for p in prompts_of(r))
        off = [n for n, _, a in asked if not agrees(said.get(n), a)]
        kinds = {}
        for _, _, a in asked:
            kinds[a["kind"]] = kinds.get(a["kind"], 0) + 1
        codes = {}
        for r in runs:
            for a in r["attempts"]:
                for c, _ in a["problems"]:
                    codes[c] = codes.get(c, 0) + 1
        points = [len(r.get("takeaways") or []) for r in good]
        print(f"\n== {model or 'both'}")
        print("valid", share(len(good), len(runs)), "| at the first try",
              share(sum(len(r["attempts"]) == 1 for r in good), len(runs)))
        print("seconds, median", round(statistics.median(sum(a["ms"] for a in r["attempts"]) for r in runs) / 1000, 1))
        print("questions with variants", len(asked), kinds)
        print("solver disagrees", share(len(off), len(asked)))
        print("right place of a choice", dict(sorted(places.items())), "| right is the longest",
              share(longest, len(choices)), "| stands out", share(stands_out, len(choices)))
        print("wrong options with a reason", share(reasons, wrong))
        print("text answer in its question", share(len(leaks), kinds.get("text", 0)), leaks)
        print("second check repeats", share(again, len(fresh)))
        print("points", points, "| problems", codes)
    keys = {n: (p, a) for n, p, a in questions(everything)}
    print("\n== disagreements, to be read by a person")
    for n, (p, a) in keys.items():
        if not agrees(said.get(n), a):
            print(f"- {n}\n  {p}\n  key {json.dumps(a, ensure_ascii=False)}\n  solver {json.dumps(said.get(n), ensure_ascii=False)}")


if __name__ == "__main__":
    # A run costs 80 requests of the subscription: a flag is never taken for a folder.
    if len(sys.argv) < 3 or sys.argv[2].startswith("-"):
        sys.exit(__doc__)
    {"run": run, "solve": solve, "report": report}[sys.argv[1]](Path(sys.argv[2]), *sys.argv[3:])
