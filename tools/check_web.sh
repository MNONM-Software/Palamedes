#!/usr/bin/env bash
# Opens some examples in a browser without a window, and compares them with the capture of the PC.
# Compiling for the web is not enough: 0.11.0 compiled, and was black in the browser.
#
#   tools/check_web.sh [folder for the images]
#
# Needs `trunk`, `python3` and Chrome. If Chrome has another name or place, set CHROME.
set -euo pipefail
cd "$(dirname "$0")/.."
out=$(realpath -m "${1:-target/check-web}")
chrome=${CHROME:-google-chrome}
command -v "$chrome" >/dev/null || { echo "Install Chrome, or set CHROME to its path" >&2; exit 1; }
examples="lights layers text town"
rm -rf "$out"
mkdir -p "$out"

for example in $examples; do
  cargo run --locked -q -p examples --bin "$example" -- --capture "$out/$example-pc.png"
  (cd examples && trunk build "$example.html" --public-url ./ --dist "$out/site/$example")
done

python3 -u -m http.server 0 --bind 127.0.0.1 --directory "$out/site" >"$out/server.log" 2>&1 &
server=$!
trap 'kill $server' EXIT
for _ in $(seq 50); do
  port=$(sed -nE 's/.* port ([0-9]+) .*/\1/p' "$out/server.log")
  [ -n "$port" ] && break
  sleep 0.1
done
[ -n "$port" ] || { cat "$out/server.log" >&2; exit 1; }

for example in $examples; do
  log="$out/$example.log"
  timeout 60 "$chrome" --headless --no-sandbox --hide-scrollbars --window-size=1280,720 \
    --use-angle=swiftshader --enable-unsafe-swiftshader --virtual-time-budget=10000 \
    --enable-logging=stderr --screenshot="$out/$example-web.png" \
    "http://127.0.0.1:$port/$example/" 2>"$log" || { cat "$log" >&2; exit 1; }
  echo "$example:"
  cargo run --locked -q -p examples --bin same_image "$out/$example-pc.png" "$out/$example-web.png" ||
    { grep CONSOLE "$log" >&2; exit 1; }
done
