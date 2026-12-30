#!/bin/bash
# 변환 시험에 쓸 소리와 동영상을 만듭니다: media.sh ffmpeg위치 만들폴더
set -e; f="$1"; here="$(cd "$(dirname "$0")" && pwd)"; mkdir -p "$2"; cd "$2"; q() { "$f" -hide_banner -loglevel error -y "$@"; }
q -f lavfi -i testsrc2=s=1920x1080:r=30:d=6 -f lavfi -i sine=440:d=6 -c:v libopenh264 -b:v 15M -pix_fmt yuv420p -c:a aac a.mp4
cp "$here/h.mov" h.mov  # HEVC 표본은 미리 만들어 둠. Windows용 FFmpeg의 HEVC 만들기(시험에만 쓰던 것)가 시험 컴퓨터에서 꺼짐
q -display_rotation 90 -i h.mov -c copy r.mov
q -f lavfi -i testsrc=s=321x241:r=10:d=3 -c:v ffv1 -pix_fmt bgr0 mute.mkv
q -f lavfi -i color=red:s=200x200 -frames:v 1 cover.jpg
q -f lavfi -i sine=440:d=5 -i cover.jpg -map 0 -map 1 -c:a libmp3lame -b:a 128k -c:v copy -disposition:v attached_pic c.mp3
q -f lavfi -i sine=440:d=3:r=96000 -c:a flac -sample_fmt s32 d.flac
head -c 200000 a.mp4 > cut.mp4; ls -l
