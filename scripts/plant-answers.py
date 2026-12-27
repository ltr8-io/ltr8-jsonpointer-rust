"""Plants one wrong answer of each kind the reader compares, or a fault of the suite as a whole,
in a copy of the hub's suite, and prints what the reader's failure has to name, one a line: the id
of a case changed, or the name of a file or of a count of the suite. A line may be followed by a
tab and the words that the reader's failure has to hold.

Each wrong answer is planted in a case that the reader runs and that nothing else would refuse: the
answer is changed in one place, and a case that holds an option or a second thing is taken only
where the member is of that thing. A case that holds a lone surrogate is skipped by the port's
declarations, so none is taken. `skipped` reads a list of planted ids and names, for each such
case, the README's table of capabilities, which the reader holds to what the cases mark, and the
skips, which it holds to the declarations: the case is not run, and is named by no failure of its
own.

usage: plant-answers.py answers HUB_CASES_DIR OUT_DIR LTR8CASES_PY
       plant-answers.py layout HUB_CASES_DIR OUT_DIR LTR8CASES_PY
       plant-answers.py skipped CASES_DIR < PLANTED
"""

import json
import shutil
import sys
from pathlib import Path

FORMATS = ["pointer", "fragment"]

REASONS = {
    "pointer": ["ENCODING", "START", "ESCAPE"],
    "fragment": ["CHARACTER", "PERCENT", "ENCODING", "START", "ESCAPE"],
}

LENGTHS = ["min_length", "max_length"]

TOKEN = {"after_last": False, "array_index": True, "value": 0}


def load(directory: Path):
    paths = sorted(directory.glob("*.json"))
    return [(p, json.loads(p.read_text(encoding="ascii"))) for p in paths]


def has_array(value) -> bool:
    """Whether a text of the case is written as its code points, which holds a lone surrogate."""
    if isinstance(value, list):
        return any(isinstance(v, int) for v in value) or any(has_array(v) for v in value)
    if isinstance(value, dict):
        return any(has_array(v) for v in value.values())
    return False


def runs(case) -> bool:
    """Whether the reader runs the case: it is none that the port declares it lacks."""
    return not has_array(case)


def tools_of(path: str):
    import importlib.util

    spec = importlib.util.spec_from_file_location("ltr8cases", path)
    tools = importlib.util.module_from_spec(spec)
    sys.modules["ltr8cases"] = tools
    spec.loader.exec_module(tools)
    return tools


def answers(loaded, tools):
    taken: set[str] = set()
    touched: set[Path] = set()
    planted: list[str] = []
    words: dict[str, str] = {}

    def plant(label, fits, mutate, said="", named=""):
        for path, data in loaded:
            for case in data["cases"]:
                if case["id"] not in taken and runs(case) and fits(case):
                    mutate(case)
                    taken.add(case["id"])
                    touched.add(path)
                    planted.append(named or case["id"])
                    if said:
                        words[case["id"]] = said
                    return case
        raise SystemExit(f"no case to plant: {label}")

    plain = lambda c: not c.get("options")
    text = lambda c: isinstance(c.get("input"), str)
    octets = lambda c: "octets" in c
    accepted = lambda c: "accepted" in c and c["format"] in FORMATS
    refusal = lambda c: isinstance(c.get("refused"), dict)
    of = lambda fmt: lambda c: c["format"] == fmt

    for fmt in FORMATS:
        is_fmt = of(fmt)
        # A token of the value read: one changed, one more, one fewer.
        plant(
            f"{fmt} a token changed",
            lambda c, f=is_fmt: f(c) and plain(c) and accepted(c) and text(c)
            and any(c["accepted"]),
            lambda c: c.update(
                accepted=[t + "0" if t else "0" for t in c["accepted"][:1]] + c["accepted"][1:]
            ),
        )
        plant(
            f"{fmt} a token more",
            lambda c, f=is_fmt: f(c) and plain(c) and accepted(c) and text(c),
            lambda c: c.update(accepted=c["accepted"] + [""]),
        )
        plant(
            f"{fmt} a token fewer",
            lambda c, f=is_fmt: f(c) and plain(c) and accepted(c) and text(c) and c["accepted"],
            lambda c: c.update(accepted=c["accepted"][1:]),
        )
        # The text written, of a read and of a value, longer and shorter.
        plant(
            f"{fmt} written",
            lambda c, f=is_fmt: f(c) and plain(c) and accepted(c) and text(c),
            lambda c: c.update(written=c["written"] + "a"),
        )
        plant(
            f"{fmt} written, shorter",
            lambda c, f=is_fmt: f(c) and plain(c) and accepted(c) and text(c)
            and len(c["written"]) > 1,
            lambda c: c.update(written=c["written"][:-1]),
        )
        plant(
            f"{fmt} written of a value",
            lambda c, f=is_fmt: f(c) and plain(c) and "value" in c and "written" in c,
            lambda c: c.update(written=c["written"] + "a"),
        )
        # A verdict: an accepted text said to be refused, and a refused one said to be accepted.
        plant(
            f"{fmt} accepted said to be refused",
            lambda c, f=is_fmt: f(c) and plain(c) and accepted(c) and text(c),
            lambda c: (c.pop("accepted"), c.pop("written"),
                       c.__setitem__("refused", {"reason": "START", "index": 0})),
        )
        plant(
            f"{fmt} refused said to be accepted",
            lambda c, f=is_fmt: f(c) and plain(c) and refusal(c) and "reason" in c["refused"]
            and text(c),
            lambda c: (c.pop("refused"), c.__setitem__("accepted", []),
                       c.__setitem__("written", "")),
        )
        # A reason, of a text and of octets.
        def other(case, fmt=fmt):
            now = case["refused"]["reason"]
            case["refused"]["reason"] = next(r for r in REASONS[fmt] if r != now)

        plant(
            f"{fmt} reason",
            lambda c, f=is_fmt: f(c) and plain(c) and refusal(c) and "reason" in c["refused"]
            and text(c),
            other,
        )
        plant(
            f"{fmt} reason of octets",
            lambda c, f=is_fmt: f(c) and octets(c) and refusal(c) and "reason" in c["refused"],
            other,
        )
        # An index, of a text and of octets.
        plant(
            f"{fmt} index",
            lambda c, f=is_fmt: f(c) and plain(c) and refusal(c) and "index" in c["refused"]
            and text(c) and c["refused"]["index"] < len(c["input"]),
            lambda c: c["refused"].update(index=c["refused"]["index"] + 1),
        )
        plant(
            f"{fmt} index of octets",
            lambda c, f=is_fmt: f(c) and octets(c) and refusal(c) and "index" in c["refused"]
            and c["refused"]["index"] > 0,
            lambda c: c["refused"].update(index=c["refused"]["index"] - 1),
        )
        # The options: refused where they make a format.
        plant(
            f"{fmt} options",
            lambda c, f=is_fmt: f(c) and refusal(c) and c["refused"].get("options") is True
            and all(v >= 0 for v in c["options"].values()),
            lambda c: c.update(options={}),
        )
    # An index past the end of its text and of its octets, and one at a character beyond ASCII.
    plant(
        "index past the end",
        lambda c: plain(c) and refusal(c) and "index" in c["refused"] and text(c),
        lambda c: c["refused"].update(index=len(c["input"]) + 1),
        "past the end",
    )
    plant(
        "index of octets past the end",
        lambda c: octets(c) and refusal(c) and "index" in c["refused"],
        lambda c: c["refused"].update(index=len(c["octets"]) // 2 + 1),
        "past the end",
    )
    plant(
        "index at a character beyond ASCII",
        lambda c: plain(c) and refusal(c) and "index" in c["refused"] and text(c)
        and c["refused"]["index"] < len(c["input"])
        and ord(c["input"][c["refused"]["index"]]) > 127,
        lambda c: c["refused"].update(index=c["refused"]["index"] + 1),
    )
    # A constraint, a count of each length, of a read and of a write, and each said otherwise.
    for name in LENGTHS:
        other = LENGTHS[1 - LENGTHS.index(name)]
        plant(
            f"constraint {name}",
            lambda c, name=name: refusal(c) and c["refused"].get("constraint") == name and text(c),
            lambda c, other=other: c["refused"].update(constraint=other),
        )
        plant(
            f"count of {name}",
            lambda c, name=name: refusal(c) and c["refused"].get("constraint") == name and text(c),
            lambda c: c["refused"].update(count=c["refused"]["count"] + 1),
        )
        plant(
            f"count of {name} of octets",
            lambda c, name=name: refusal(c) and c["refused"].get("constraint") == name
            and octets(c),
            lambda c: c["refused"].update(count=c["refused"]["count"] + 1),
        )
        plant(
            f"count of {name} of a write",
            lambda c, name=name: refusal(c) and c["refused"].get("constraint") == name
            and "value" in c,
            lambda c: c["refused"].update(count=c["refused"]["count"] - 1),
        )
        plant(
            f"constraint {name} of a write",
            lambda c, name=name: refusal(c) and c["refused"].get("constraint") == name
            and "value" in c,
            lambda c, other=other: c["refused"].update(constraint=other),
        )
    # Version 3's: a value written under options, said to be written otherwise or refused; a value
    # refused, said to be written; and a spelling out of bounds said to be written as it is.
    plant(
        "a value written under options",
        lambda c: "value" in c and "written" in c and c.get("options"),
        lambda c: c.update(written=c["written"] + "a"),
    )
    plant(
        "a value written, said to be refused",
        lambda c: "value" in c and "written" in c and c.get("options"),
        lambda c: (c.pop("written"), c.__setitem__("refused", {"constraint": "max_length",
                                                               "count": 0})),
    )
    plant(
        "a value refused for a length, said to be written",
        lambda c: "value" in c and refusal(c) and c["refused"].get("constraint") in LENGTHS,
        lambda c: (c.pop("refused"), c.__setitem__("written", "/")),
    )
    plant(
        "a value refused for a length, said to be refused for a reason",
        lambda c: "value" in c and refusal(c) and c["refused"].get("constraint") in LENGTHS,
        lambda c: c.__setitem__("refused", {"reason": "ESCAPE"}),
    )
    # A spelling out of bounds whose bound is moved to what it writes reads and writes as it now
    # says, and is one fewer than the README lists: the count of them fails.
    plant(
        "a spelling out of bounds, its bound moved to what it writes",
        lambda c: accepted(c) and "min_length" in c.get("options", {}) and text(c)
        and len(c["written"]) < c["options"]["min_length"],
        lambda c: c["options"].update(min_length=len(c["written"])),
        named="the spellings out of bounds that the README lists are each refused",
    )
    plant(
        "a spelling out of bounds, written otherwise",
        lambda c: accepted(c) and "min_length" in c.get("options", {}) and text(c)
        and len(c["written"]) < c["options"]["min_length"],
        lambda c: c.update(written=c["written"] + "A"),
    )
    plant(
        "options that make a format, said to make none",
        lambda c: accepted(c) and c.get("options") and text(c),
        lambda c: (c.pop("accepted"), c.pop("written"), c.pop("input"),
                   c.__setitem__("refused", {"options": True})),
    )
    # A constraint said to be a reason, and a reason said to be a constraint.
    plant(
        "constraint said to be a reason",
        lambda c: refusal(c) and "constraint" in c["refused"] and text(c),
        lambda c: c.__setitem__("refused", {"reason": "START", "index": 0}),
    )
    plant(
        "reason said to be a constraint",
        lambda c: plain(c) and refusal(c) and "reason" in c["refused"] and text(c),
        lambda c: c.__setitem__("refused", {"constraint": "max_length", "count": 1}),
    )
    # Each member of a token's answer, and one left out.
    for member in ["array_index", "after_last"]:
        plant(
            f"array-index {member}",
            lambda c, member=member: c["format"] == "array-index" and "value" not in c["accepted"]
            and not c["accepted"]["array_index"] and not c["accepted"]["after_last"],
            lambda c, member=member: c["accepted"].update({member: True}),
        )
    plant(
        "array-index value",
        lambda c: c["format"] == "array-index" and "value" in c["accepted"],
        lambda c: c["accepted"].update(value=c["accepted"]["value"] + 1),
    )
    plant(
        "array-index value left out",
        lambda c: c["format"] == "array-index" and "value" in c["accepted"],
        lambda c: c["accepted"].pop("value"),
    )

    for path, data in loaded:
        if path in touched:
            laid_out = tools.dump_family(data["family"], data["about"], data["cases"])
            path.write_text(laid_out, encoding="ascii")
    return [f"{id}\t{words[id]}" if id in words else id for id in planted]


def layout(out: Path, tools):
    """Faults of the suite as a whole: an id twice, a byte beyond ASCII, cases more than the pin's
    counts, and a limit in the README, which the port has no refusal for."""
    files = sorted(out.glob("*.json"))
    notes = []
    one, two, three = files[0], files[1], files[2]
    cases = [c for _, d in load(out) for c in d["cases"]]
    lines = one.read_text(encoding="ascii").split("\n")
    first = json.loads(lines[1].rstrip(","))
    second = json.loads(lines[2].rstrip(","))
    second["id"] = first["id"]
    lines[2] = json.dumps(second) + ("," if lines[2].endswith(",") else "")
    one.write_text("\n".join(lines), encoding="ascii")
    notes.append(f"{one.name}\t{first['id']} appears twice")
    raw = two.read_bytes()
    two.write_bytes(raw.replace(b'"about": "', b'"about": "\xc3\xa9', 1))
    notes.append(f"{two.name}\tneither printable ASCII nor a line feed")
    # Two cases that pass, more than the pin holds: octets refused for a length, whose capabilities
    # the README is made to count, and options below 0. The counts alone fail them.
    data = json.loads(three.read_text(encoding="ascii"))
    extra = [
        next(c for c in cases if runs(c) and "octets" in c and "count" in c.get("refused", {})),
        next(c for c in cases if any(v < 0 for v in c.get("options", {}).values())),
    ]
    for at, case in enumerate(extra):
        data["cases"].append(dict(case, id=f"{data['family']}.planted.{at}"))
    three.write_text(tools.dump_family(data["family"], data["about"], data["cases"]), "ascii")
    notes += [
        "the families",
        "the formats",
        "files, cases, run and skipped",
        "the capabilities",
        "the cases of octets are run, and none is skipped",
        "the cases of an option below 0 are run, as refusals of the options",
    ]
    readme = out / "README.md"
    text = readme.read_text(encoding="utf-8")
    none = "No refusal of this library is a limit.\n"
    assert text.count(none) == 1, "the README states its limits otherwise"
    row = (
        "| Refusal | Reads | What it holds | Bound |\n|---|---|---|---|\n"
        "| `ESCAPE` | `pointer` | a token | 1 |\n"
    )
    text = text.replace(none, row)
    for capability in ["octets", "count"]:
        cells = f"| `{capability}` | "
        at = text.index(cells) + len(cells)
        figure = text[at:].split(" ", 1)[0]
        text = text[:at] + str(int(figure) + 1) + text[at + len(figure):]
    readme.write_text(text, encoding="utf-8")
    notes.append("README.md\tthe limits")
    return notes


def skipped(directory: Path, planted: list[str]):
    held = {c["id"]: c for _, data in load(directory) for c in data["cases"]}
    named = []
    for id in planted:
        if id in held and not runs(held[id]):
            named += ["README.md\tthe table of capabilities", "each skip is marked"]
        else:
            named.append(id)
    return named


def main():
    kind = sys.argv[1]
    if kind == "skipped":
        lines = [line.split("\t")[0] for line in sys.stdin.read().splitlines() if line]
        print("\n".join(skipped(Path(sys.argv[2]), lines)))
        return
    source, out, tools = Path(sys.argv[2]), Path(sys.argv[3]), tools_of(sys.argv[4])
    if out.exists():
        shutil.rmtree(out)
    shutil.copytree(source, out)
    notes = layout(out, tools) if kind == "layout" else answers(load(out), tools)
    print("\n".join(notes))


main()
