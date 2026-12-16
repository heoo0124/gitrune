#!/usr/bin/env bash
# T-002 acceptance: build the CodeEditor probe bin, run its headless layout assertions, then
# render the T2 evidence (screenshot + element tree) and print the key element rects.
set -euo pipefail

cd "$(dirname "$0")/.."

cargo build --bin t002_code_editor
cargo test --bin t002_code_editor -- --nocapture

./target/debug/t002_code_editor --snap /tmp/t002-code-editor.png --size 1200x800
./target/debug/t002_code_editor --tree /tmp/t002-code-editor-tree.json --size 1200x800

python3 -c 'import json; d=json.load(open("/tmp/t002-code-editor-tree.json")); print("viewport:", d.get("viewport"), "warnings:", d.get("warnings")); [print("%s: rect=%s" % (e.get("key"), e.get("rect"))) for e in d["elements"] if e.get("key") in ("probe-root", "code-editor", "scroll", "input", "gutter-numbers", "fold-16")]'
