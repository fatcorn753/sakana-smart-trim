#!/bin/sh
set -eu

HERE="$(CDPATH= cd -- "$(dirname -- "$0")" && pwd)"
if [ ! -f "$HERE/smart_trim.wasm" ]; then
  echo "error: smart_trim.wasm not found; run ./build.sh first" >&2
  exit 1
fi

case "$(uname -s)" in
  Darwin) BASE="$HOME/Library/Application Support/ai.sakana.sakanacode/wasm_middleware/smart-trim" ;;
  *)      BASE="${XDG_CONFIG_HOME:-$HOME/.config}/ai.sakana.sakanacode/wasm_middleware/smart-trim" ;;
esac

mkdir -p "$BASE"
cp "$HERE/manifest.toml" "$HERE/smart_trim.wasm" "$BASE/"
echo "Installed @me/smart-trim to: $BASE"
echo "Verify with: sakana module list"
