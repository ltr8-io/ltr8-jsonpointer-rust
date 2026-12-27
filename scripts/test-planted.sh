#!/usr/bin/env bash
#
# Plants wrong answers in a copy of the hub's suite and runs the suite's reader on it. The reader
# has to fail, and to name every case planted. A reader that passes, or that misses one, is the
# fault. Four plantings are run: the hub's own seven (an index, a value, a verdict, a written text,
# a count, a value written under options, a writer's reason), one wrong answer of each kind the
# reader compares (scripts/plant-answers.py), the hub's faults of the parts that version 3 of the
# case format adds, and faults of the suite as a whole. Needs python3 and the suite that
# scripts/fetch-references.sh fetches.

set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."

HUB=".references/hubs/ltr8-jsonpointer"
CASES="$HUB/conformance/cases"
TOOLS="$HUB/conformance/tools/ltr8cases.py"
COPY="$(mktemp -d)"
trap 'rm -rf "$COPY"' EXIT

missed=0

# run <name>: the copy planted in $COPY/<name>/conformance/cases, and the list of what was planted
# in $COPY/<name>/planted, each line the id of a case or the name of a file or a count that the
# output names.
run() {
  local name="$1"
  # A planting may change the README, and keeps the copy's own.
  local cases="$COPY/$name/conformance/cases"
  [ -f "$cases/README.md" ] || cp "$CASES/README.md" "$cases/"
  if LTR8_HUB_JSONPOINTER="$COPY/$name" cargo test --locked --test hub \
    the_port_answers_every_case >"$COPY/$name/output" 2>&1; then
    echo "the reader passed a suite with wrong answers in it ($name)" >&2
    missed=1
    return
  fi
  # A line is a name, and may be followed by a tab and the words that the reader's failure holds.
  # A failure begins with the name, and a fault of a case names it after its file.
  while IFS=$'\t' read -r id words; do
    if ! grep -q "[\" ]$id: .*${words}" "$COPY/$name/output"; then
      echo "the reader did not name $id${words:+ for $words} ($name)" >&2
      missed=1
    fi
  done <"$COPY/$name/planted"
}

# The hub's own plantings. One falls on a case of a lone surrogate, which the port skips: the
# reader has no answer of it to compare, and the README's table of capabilities, which no longer
# counts what the cases mark, and the skips, which no longer match the declarations, are what fail.
mkdir -p "$COPY/hub/conformance/cases"
python3 -I "$TOOLS" plant --kind answer --cases "$CASES" --out "$COPY/hub/conformance/cases" \
  | tee "$COPY/hub/notes"
python3 -I scripts/plant-answers.py skipped "$COPY/hub/conformance/cases" <"$COPY/hub/notes" \
  >"$COPY/hub/planted"
run hub

# One of each kind the reader compares.
mkdir -p "$COPY/members/conformance"
python3 -I scripts/plant-answers.py answers "$CASES" "$COPY/members/conformance/cases" "$TOOLS" \
  | tee "$COPY/members/planted"
run members

# The faults of version 3's parts: a count dropped, moved or out of its place, options put beside a
# value, and a row of the README's writer's reasons dropped. A value that its new options still
# write passes, and the README's table of capabilities, which counts its options, is what fails.
mkdir -p "$COPY/write/conformance"
python3 -I "$TOOLS" plant --kind write --cases "$CASES" --out "$COPY/write/conformance/cases" \
  | tee "$COPY/write/notes"
sed -e 's/^README\.md: .*/README.md\tthe writer.s reasons/' \
  -e 's/^[^:]*: options of a length beside a value .*/README.md\tthe table of capabilities/' \
  -e 's/^\([^:]*\): .*/\1/' "$COPY/write/notes" >"$COPY/write/planted"
run write

# Faults of the suite as a whole, which the reader names with their file or their count.
mkdir -p "$COPY/layout/conformance"
python3 -I scripts/plant-answers.py layout "$CASES" "$COPY/layout/conformance/cases" "$TOOLS" \
  | tee "$COPY/layout/planted"
run layout

[ "$missed" = 0 ] && echo "the reader failed, and named each planted case"
exit "$missed"
