#!/usr/bin/env bash
set -euo pipefail
output=${1:?Usage: scripts/record-gallery-motion.sh output.mp4}
mkdir -p -- "$(dirname -- "$output")"
scratch=$(mktemp -d "$(dirname -- "$output")/.plico-record-XXXXXXXX")
trap 'rm -rf -- "$scratch"' EXIT
GALLERY_RECIPE=scripts/record-gallery-motion.tyl GALLERY_OUTPUT="$scratch" \
  cargo run --locked --profile ci -p gallery-tyle-tests --features gpu-tests
ffmpeg -hide_banner -loglevel error -framerate 60 -i "$scratch/frame-%d.png" \
  -vf 'pad=ceil(iw/2)*2:ceil(ih/2)*2' -c:v libx264 -pix_fmt yuv420p -movflags +faststart "$scratch/output.mp4"
mv -f -- "$scratch/output.mp4" "$output"
