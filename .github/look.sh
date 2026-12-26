#!/usr/bin/env bash
# look.sh <program> <prefix> [scene...]: the same screens of Stiva for two builds, to lay them side by side.
# The frame of the window sits at 20,20 on the screen in both, so the same clicks work and the crop is the same.
set -uo pipefail
bin="$(realpath "$1")"; prefix="$2"; shift 2
only=("$@")
here="$(cd "$(dirname "$0")" && pwd)"
out="$PWD/shots"; mkdir -p "$out"
export HOME=/home/user XDG_CONFIG_HOME=/home/user/.config
videos="$HOME/Videos"
mkdir -p "$videos/Stiva" "$XDG_CONFIG_HOME/fontconfig"
printf 'XDG_VIDEOS_DIR="$HOME/Videos"\n' > "$XDG_CONFIG_HOME/user-dirs.dirs"
cat > "$XDG_CONFIG_HOME/fontconfig/fonts.conf" <<'XML'
<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "fonts.dtd">
<fontconfig>
  <alias><family>sans-serif</family><prefer><family>Noto Sans</family></prefer></alias>
</fontconfig>
XML
ff="$STIVA_FFDIR/ffmpeg -loglevel error -y"
make_video() {
    [ -f "$videos/$1" ] || $ff -f lavfi -i "testsrc2=size=$2:rate=30" -f lavfi -i "sine=frequency=440:sample_rate=44100" \
        -t "$3" -c:v libx264 -preset ultrafast -pix_fmt yuv420p -c:a aac -ac 1 "$videos/$1"
}
make_video "Holiday clip 1080p.mp4" 1920x1080 20
make_video "Interview.mp4" 1280x720 30
make_video "Concert.mp4" 1920x1080 40
if [ ! -f "$videos/Festival.mkv" ]; then
    printf '1\n00:00:01,000 --> 00:00:03,000\nHello\n' > /tmp/s.srt
    $ff -f lavfi -i "testsrc2=size=1280x720:rate=25" -f lavfi -i "sine=frequency=440:sample_rate=48000" -i /tmp/s.srt -t 20 \
        -map 0:v -map 1:a -map 1:a -map 1:a -map 2:s -map 2:s -c:v libx264 -preset ultrafast -pix_fmt yuv420p -c:a ac3 -ac 2 -c:s srt \
        -metadata:s:a:0 language=ita -metadata:s:a:1 language=eng -metadata:s:a:2 language=jpn -metadata:s:a:2 title=Commentary \
        -metadata:s:s:0 language=ita -metadata:s:s:1 language=eng -disposition:s:1 forced "$videos/Festival.mkv"
fi
[ -f "$videos/Song.flac" ] || $ff -f lavfi -i "sine=frequency=330:sample_rate=44100" -t 90 "$videos/Song.flac"
echo "not a video" > "$videos/Notes.txt"
echo "nor is this" > "$videos/Shopping list.txt"

app=""; xvfb=""; W=1100; H=760; number=98
finish() {
    [ -n "$app" ] && kill "$app" 2>/dev/null && wait "$app" 2>/dev/null
    [ -n "$xvfb" ] && kill "$xvfb" 2>/dev/null && wait "$xvfb" 2>/dev/null
    app=""; xvfb=""
}
trap finish EXIT
want() { [ ${#only[@]} = 0 ] && return 0; for s in "${only[@]}"; do [ "$s" = "$1" ] && return 0; done; return 1; }
# scene <name> <width> <height> <seed words> -- <files>: writes the settings and the queue in a folder of their own, opens the program.
scene() {
    finish
    name="$1"; W="$2"; H="$3"; shift 3
    local seed=()
    while [ $# -gt 0 ] && [ "$1" != "--" ]; do seed+=("$1"); shift; done
    [ $# -gt 0 ] && shift
    echo "== $prefix $name"
    export XDG_DATA_HOME="$HOME/data/$prefix-$name"
    python3 "$here/look-seed.py" "$XDG_DATA_HOME/stiva" "$W" "$H" "$videos" "${seed[@]}"
    number=$((number + 1))
    Xvfb ":$number" -screen 0 $((W + 60))x$((H + 60))x24 -nolisten tcp > /dev/null 2>&1 & xvfb=$!
    export DISPLAY=":$number" LIBGL_ALWAYS_SOFTWARE=1
    sleep 1.5
    [ "$prefix" = new ] && python3 "$here/look-frame.py"
    env ${ENVV:-X=1} RUST_LOG=info "$bin" "$@" > "$out/$prefix-$name.txt" 2>&1 & app=$!
    sleep "${START:-6}"
    xdotool search --name '^Stiva$' windowfocus 2>/dev/null
    sleep 0.5
    kill -0 "$app" 2>/dev/null || echo "!! $prefix $name: the program is not running"
}
# GPUI moves a window it finds at 0,0 (here the frame and its shadow) two pixels to the right.
X=20; [ "$prefix" = new ] && X=22
raw() { sleep "${2:-0.8}"; import -window root -crop "${W}x${H}+$X+20" +repage "$out/$prefix-$1.png"; }
# The pointer goes through the title bar on its way out: GPUI keeps lit what was under it when it left.
shot() { xdotool mousemove 500 37; sleep 0.15; xdotool mousemove $((W + 50)) $((H + 50)); raw "$@"; }
at() { xdotool mousemove $(($1 + X)) $(($2 + 20)); sleep 0.25; }
click() { at "$1" "$2"; xdotool mousedown 1; sleep 0.08; xdotool mouseup 1; sleep "${3:-0.5}"; }
wheel() { at "$1" "$2"; for _ in $(seq "$3"); do xdotool click "${4:-5}"; sleep 0.03; done; sleep 0.6; }
combo() { xdotool keydown ctrl; sleep 0.15; xdotool key "$1"; sleep 0.15; xdotool keyup ctrl; sleep 0.5; }

H1="$videos/Holiday clip 1080p.mp4"
. "$here/look-scenes.sh"
finish
ls "$out" | head -200
