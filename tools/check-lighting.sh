#!/bin/sh
# Positive and negative controls. This check needs a CPU only.
set -eu
cd "$(dirname "$0")/.."
out=${1:-artifacts/lighting}
cargo build --release --locked -p aion-inspect
inspect="${CARGO_TARGET_DIR:-target}/release/aion-inspect"
"$inspect" lab "$out" --size 160 --reference-spp 1024 --candidate-spp 128
"$inspect" hdr "$out/display-2020.exr" "$out/display" --encoding linear2020 --max-over 0 --max-negative 0
"$inspect" sequence "$out/stable" --encoding linear2020 --frame "$out/display-2020.exr" --frame "$out/display-2020.exr" --max-over 0 --max-mean-step 0
"$inspect" compare "$out/beauty.png" "$out/beauty.png" "$out/identity" --max-p95 0
"$inspect" gi "$out/indirect.exr" "$out/candidate.exr" "$out/match" --mask "$out/guard.png" --previous "$out/previous.exr" --max-nrmse 0.09 --max-flicker 0.012 --max-leak 0.000001
expect_rejection() {
  if "$@"; then
    echo "Inspection accepted an injected fault" >&2
    exit 1
  else
    code=$?
    test "$code" -eq 1 || { echo "Tool failed before inspecting the pixels" >&2; exit "$code"; }
  fi
}
expect_rejection "$inspect" hdr "$out/over-peak.exr" "$out/rejected-peak" --encoding linear2020 --max-over 0
expect_rejection "$inspect" sequence "$out/rejected-flash" --encoding linear2020 --frame "$out/display-2020.exr" --frame "$out/over-peak.exr" --max-over 0
expect_rejection "$inspect" compare "$out/beauty.png" "$out/albedo.png" "$out/rejected-color" --max-p95 2
if "$inspect" hdr "$out/beauty.png" "$out/invalid-signal" --encoding linear2020; then
  echo "SDR screenshot was accepted as linear HDR" >&2
  exit 1
else
  test "$?" -eq 2 || exit 1
fi
expect_rejection "$inspect" gi "$out/indirect.exr" "$out/leak.exr" "$out/rejected-leak" --mask "$out/guard.png" --max-leak 0.000001
echo "Valid captures passed. Caught a peak, a flash, a color change, a mislabeled SDR capture and a light leak."
