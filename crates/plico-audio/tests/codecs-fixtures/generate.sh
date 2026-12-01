#!/bin/sh
# Generate the stereo tones from a formula. FFmpeg is only needed to regenerate.
set -eu
cd "$(dirname "$0")"
sample=$(mktemp --suffix=.wav)
trap 'rm -f "$sample"' EXIT
ffmpeg -loglevel error -y -f lavfi -i 'aevalsrc=0.45*sin(2*PI*350*t)|0.12*sin(2*PI*800*t):s=32000:d=0.24' -c:a pcm_s16le "$sample"
encode() { ffmpeg -loglevel error -y -i "$sample" -map_metadata -1 -fflags +bitexact -flags:a +bitexact "$@"; }
encode -c:a flac tone.flac
encode -c:a libmp3lame -b:a 96k tone.mp3
encode -c:a libvorbis -q:a 3 tone.ogg
encode -c:a aac -b:a 96k -f adts tone.aac
encode -c:a aac -b:a 96k tone.m4a
encode -c:a aac -b:a 96k -movflags +empty_moov+default_base_moof -frag_duration 64000 fragmented.m4a
encode -c:a alac lossless.m4a
encode -c:a flac -strict experimental -f mp4 flac.mp4

# Six distinguishable constant channels, so a downmix is visible in every frame.
ffmpeg -loglevel error -y -f lavfi \
  -i 'aevalsrc=0.25|-0.125|0.5|-0.5|0.75|-0.75:s=48000:d=0.12:c=5.1' \
  -map_metadata -1 -fflags +bitexact -flags:a +bitexact -sample_fmt s16 -c:a flac \
  -write_header true -metadata_header_padding 0 surround.flac
