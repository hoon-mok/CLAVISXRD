#!/usr/bin/env bash
# SPDX-License-Identifier: Apache-2.0
# Every automated check of the repository: Rust tests, fixture integrity, the WASM smoke test
# the web tests and build, and the bridge tests. Exits non-zero at the first failing step.
set -euo pipefail
cd "$(dirname "$0")/.."

echo "== cargo test --release"
cargo test --release
echo "== check_fixtures"
python3 tools/golden/check_fixtures.py
if [ -f web/pkg/clavisxrd.js ]; then
  echo "== wasm smoke"
  node tools/wasm_smoke.mjs
else
  echo "== wasm smoke skipped: web/pkg not built"
fi
echo "== web test + build"
(cd web && npm test && npm run build)
echo "== bridge test"
(cd bridge && node --test)
echo "CHECK_OK"
