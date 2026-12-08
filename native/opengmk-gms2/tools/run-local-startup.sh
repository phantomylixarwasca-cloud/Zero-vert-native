#!/usr/bin/env bash
# Local-only diagnostic: never downloads or uploads game files.
set -euo pipefail
umask 077
if [[ $# -lt 1 || $# -gt 2 ]]; then
  echo "Usage: bash $0 /absolute/path/data.win [ordered|room-only]" >&2
  exit 2
fi
root="$(cd "$(dirname "${BASH_SOURCE[0]}")/.." && pwd -P)"
input="$(realpath -- "$1")"
mode="${2:-ordered}"
case "$mode" in
  ordered) export ZERO_GLOBAL_INIT=1 ;;
  room-only) export ZERO_GLOBAL_INIT=0 ;;
  *) echo "Invalid diagnostic mode: $mode" >&2; exit 2 ;;
esac
[[ -f "$input" ]] || { echo "data.win not found" >&2; exit 2; }
expected=169cdb80a94561b311a6a1e0e9b86f4fcd1235f332829a0693701ccb2e348092
actual="$(sha256sum -- "$input")"
actual="${actual%% *}"
[[ "$actual" == "$expected" ]] || { echo "Unsupported original data.win SHA-256" >&2; exit 2; }
work="$(mktemp -d "${TMPDIR:-/tmp}/zero-startup.XXXXXXXX")"
echo "Private local output: $work"
mkdir "$work/saves"
if [[ -n "${ZERO_COMPILER_BUNDLE:-}" ]]; then
  bundle="$(realpath -- "$ZERO_COMPILER_BUNDLE")"
  compiler="$bundle/target/release/examples/emit_private_linked"
  headers="$bundle/runtime"
  [[ -f "$compiler" && -f "$headers/zero_native_global_init.h" ]] || {
    echo "Extract the matching compiler artifact first" >&2; exit 2;
  }
  chmod u+x "$compiler"
else
  command -v cargo >/dev/null || { echo "Cargo or ZERO_COMPILER_BUNDLE required" >&2; exit 2; }
  CARGO_TARGET_DIR="$work/target" cargo build --offline --release --manifest-path "$root/Cargo.toml" --example emit_private_linked
  compiler="$work/target/release/examples/emit_private_linked"
  headers="$root/runtime"
fi
command -v clang >/dev/null || { echo "Clang is required" >&2; exit 2; }
"$compiler" "$input" "$work/generated.c" > "$work/report"
grep -E '^private (GEN8 startup|global initialization coverage|link generation|builtin link coverage)' "$work/report" || true
clang -O0 -std=c11 -w -I "$headers" "$work/generated.c" -lm -o "$work/first-room"
# The legacy synthetic fixtures have a large diagnostic stack at -O0.
ulimit -s unlimited
set +e
timeout 120s stdbuf -oL -eL "$work/first-room" "$input" "$work/saves/" > "$work/trace" 2>&1
status=$?
set -e
grep -E '^Private (ordered global startup|original room startup fixture|original persistent room|original room step fixture)' "$work/trace" || true
echo "Diagnostic exit: $status. Full local trace: $work/trace"
echo "Do not publish generated.c, the full trace or original game data."
exit "$status"
