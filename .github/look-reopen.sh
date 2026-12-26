#!/usr/bin/env bash
# look-reopen.sh <program>: opens and closes the window four times on X11, on sway and on mutter (GNOME), and prints the size the
# program kept after each: it has to stay the one of the first run. No size is given at first, so the first run keeps its own.
set -uo pipefail
bin="$(realpath "$1")"
here="$(cd "$(dirname "$0")" && pwd)"
out="$PWD/shots"; mkdir -p "$out"
export HOME=/home/user XDG_CONFIG_HOME=/home/user/.config LIBGL_ALWAYS_SOFTWARE=1 RUST_LOG=info
bad=0
size() { python3 -c 'import json,sys; g=json.load(open(sys.argv[1]))["window"]; print(*(g["size"] if g else ["none"]))' "$XDG_DATA_HOME/stiva/settings.json"; }
runs() { # name, command that prints the size the desktop sees
    export XDG_DATA_HOME="$HOME/data/reopen-$1"
    mkdir -p "$XDG_DATA_HOME"
    local first="" now
    for n in 1 2 3 4; do
        "$bin" > "$out/reopen-$1-$n.txt" 2>&1 & local app=$!
        sleep 5
        now="$(size)"
        echo "$1, run $n: kept $now, seen $($2)"
        kill "$app"; wait "$app" 2>/dev/null
        [ -z "$first" ] && first="$now"
        [ "$now" = "$first" ] && [ "$now" = "1100.0 760.0" ] || { echo "!! $1: the size changed"; bad=1; }
    done
}
seen_x11() { xdotool search --name '^Stiva$' getwindowgeometry | tr '\n' ' '; }
seen_sway() { swaymsg -t get_tree | python3 -c '
import json, sys
def walk(n):
    if n.get("app_id") == "stiva": print(n["rect"], n["geometry"])
    for c in n.get("nodes", []) + n.get("floating_nodes", []): walk(c)
walk(json.load(sys.stdin))'; }
unset WAYLAND_DISPLAY
Xvfb :77 -screen 0 1500x1000x24 -nolisten tcp -noreset > /dev/null 2>&1 & x=$!
sleep 1.5
DISPLAY=:77 python3 "$here/look-frame.py"
export DISPLAY=:77; runs x11 seen_x11; unset DISPLAY
kill "$x"
# The same on a desktop that draws the frames itself.
Xvfb :78 -screen 0 1500x1000x24 -nolisten tcp -noreset > /dev/null 2>&1 & x=$!
sleep 1.5
export DISPLAY=:78; runs x11-bare seen_x11; unset DISPLAY
kill "$x"

export XDG_RUNTIME_DIR="$(mktemp -d)"; chmod 700 "$XDG_RUNTIME_DIR"
cat > /tmp/sway-reopen.conf <<CONF
output HEADLESS-1 resolution 1500x1000 position 0 0
xwayland disable
for_window [app_id="stiva"] floating enable, border csd
CONF
WLR_BACKENDS=headless WLR_LIBINPUT_NO_DEVICES=1 WLR_RENDERER=pixman dbus-run-session sway -c /tmp/sway-reopen.conf > "$out/reopen-sway.txt" 2>&1 & w=$!
sleep 3
export WAYLAND_DISPLAY="$(cd "$XDG_RUNTIME_DIR" && ls -d wayland-? | head -1)" SWAYSOCK="$(ls "$XDG_RUNTIME_DIR"/sway-ipc.*.sock)"
runs sway seen_sway
swaymsg exit; wait "$w" 2>/dev/null

unset WAYLAND_DISPLAY SWAYSOCK
dbus-run-session mutter --headless --wayland --no-x11 --virtual-monitor 1500x1000 --wayland-display wayland-9 > "$out/reopen-mutter.txt" 2>&1 & m=$!
sleep 4
export WAYLAND_DISPLAY=wayland-9
[ -S "$XDG_RUNTIME_DIR/wayland-9" ] && runs mutter true || { echo "mutter did not start"; tail -5 "$out/reopen-mutter.txt"; }
kill "$m" 2>/dev/null
exit $bad
