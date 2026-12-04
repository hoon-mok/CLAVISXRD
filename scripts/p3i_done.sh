#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Fast completion check of plan P3-I: every plan row is ticked and the recorded full check
# (bash scripts/check.sh, which takes minutes) ended with CHECK_OK at the current commit.
set -euo pipefail
cd "$(dirname "$0")/.."
plan=plans/clavisxrd-p3i-mmff94.md
log=.litclaude/evidence/clavisxrd-p3i-mmff94/final-check.txt
if grep -qE '^- \[ \] ' "$plan"; then echo "open rows in $plan"; exit 1; fi
[ -f "$log" ] || { echo "missing $log"; exit 1; }
grep -q '^CHECK_OK$' "$log" || { echo "no CHECK_OK in $log"; exit 1; }
grep -q "^commit $(git rev-parse HEAD)$" "$log" || { echo "$log is not from the current commit"; exit 1; }
# HANDOFF.md is the owner's own work in progress and is never part of this plan.
dirty="$(git status --porcelain --untracked-files=no | grep -v ' HANDOFF.md$' || true)"
[ -z "$dirty" ] || { echo "uncommitted changes"; exit 1; }
echo P3I_DONE
