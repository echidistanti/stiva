#!/usr/bin/env bash
# Rifà gli screenshot del README: Stiva su un server X virtuale un po' più grande della sua finestra (1100×760), con
# video finti fatti da ffmpeg in /home/user/Videos e l'ffmpeg indicato da STIVA_FFDIR. Niente clic: i file arrivano dalla
# riga di comando e la codifica parte con Ctrl+Invio. Le immagini, ritagliate sulla cornice della finestra, finiscono in
# shots/, da controllare e copiare in docs/. Servono xdotool, imagemagick e python3-xlib.
set -euo pipefail
bin="$PWD/target/release/stiva"
out="$PWD/shots"
mkdir -p "$out"

export HOME=/home/user XDG_DATA_HOME=/home/user/.local/share XDG_CONFIG_HOME=/home/user/.config
videos="$HOME/Videos"
mkdir -p "$videos/Stiva" "$XDG_CONFIG_HOME" "$XDG_DATA_HOME"
# La cartella Video del sistema, da cui Stiva ricava dove salvare (~/Videos/Stiva).
printf 'XDG_VIDEOS_DIR="$HOME/Videos"\n' > "$XDG_CONFIG_HOME/user-dirs.dirs"
# Stiva usa il font che fontconfig dà per "sans-serif": Noto Sans, come su Fedora, invece del DejaVu di Ubuntu.
mkdir -p "$XDG_CONFIG_HOME/fontconfig"
cat > "$XDG_CONFIG_HOME/fontconfig/fonts.conf" <<'XML'
<?xml version="1.0"?>
<!DOCTYPE fontconfig SYSTEM "fonts.dtd">
<fontconfig>
  <alias><family>sans-serif</family><prefer><family>Noto Sans</family></prefer></alias>
</fontconfig>
XML
fc-match sans-serif

# Tre video finti: un'immagine di prova che si muove e un tono, come una clip qualsiasi.
make_video() { # nome, larghezza x altezza, secondi
    "$STIVA_FFDIR/ffmpeg" -loglevel error -y -f lavfi -i "testsrc2=size=$2:rate=30" -f lavfi -i "sine=frequency=440:sample_rate=44100" \
        -t "$3" -c:v libx264 -preset ultrafast -pix_fmt yuv420p -c:a aac -ac 1 "$videos/$1"
}
make_video "Holiday clip 1080p.mp4" 1920x1080 20
make_video "Interview.mp4" 1280x720 30
make_video "Concert.mp4" 1920x1080 40

# La finestra si apre al centro: con 30 punti in più per lato la sua cornice comincia a 30,30.
Xvfb :99 -screen 0 1160x820x24 -nolisten tcp -noreset &
export DISPLAY=:99 LIBGL_ALWAYS_SOFTWARE=1
sleep 2
# Stiva disegna da sé la cornice solo dove un gestore di finestre dice di saperlo fare: qui non ce n'è uno, e lo si dichiara.
python3 - <<'PY'
from Xlib import Xatom, display

d = display.Display()
root = d.screen().root
root.change_property(d.intern_atom("_NET_SUPPORTED"), Xatom.ATOM, 32, [d.intern_atom("_GTK_FRAME_EXTENTS")])
root.change_property(d.intern_atom("_NET_SUPPORTING_WM_CHECK"), Xatom.WINDOW, 32, [root.id])
d.sync()
PY

# Prima di ogni scatto il puntatore va sulla barra del titolo, dove non evidenzia niente.
shot() { xdotool mousemove 580 45; sleep "${2:-1.5}"; import -window root -crop 1100x760+30+30 +repage "$out/$1.png"; }
# Aspetto e colore, scritti nelle impostazioni che Stiva ha lasciato, a finestra chiusa.
dress() {
    pkill -x stiva && sleep 2 || true
    python3 - "$XDG_DATA_HOME/stiva/settings.json" "$1" "$2" <<'PY'
import json, pathlib, sys
p = pathlib.Path(sys.argv[1])
p.write_text(json.dumps(json.loads(p.read_text()) | {"mode": sys.argv[2], "accent": sys.argv[3]}))
PY
}
# $@: i file da aprire.
open_app() {
    pkill -x stiva && sleep 1 || true
    "$bin" "$@" &
    sleep 20
    pgrep -x stiva > /dev/null || { echo "Stiva non è partita" >&2; exit 1; }
    # Senza un window manager nessuno dà il fuoco alla finestra, e i tasti non arriverebbero.
    xdotool search --sync --name '^Stiva$' windowfocus --sync
}

# Il primo avvio segue il sistema, che qui è chiaro.
open_app "$videos/Holiday clip 1080p.mp4"
shot light
xdotool keydown ctrl sleep 0.2 key comma sleep 0.2 keyup ctrl
shot light-options
dress light green
open_app "$videos/Holiday clip 1080p.mp4" "$videos/Interview.mp4" "$videos/Concert.mp4"
shot light-green-queue

# Le immagini del README: l'aspetto scuro, con il colore di casa.
dress dark magenta
# Un file solo: si apre nell'editor, con i preset accanto.
open_app "$videos/Holiday clip 1080p.mp4"
shot editor

# Tre file insieme: vanno dritti in coda, che si apre da sola.
open_app "$videos/Holiday clip 1080p.mp4" "$videos/Interview.mp4" "$videos/Concert.mp4"
shot queue

# Ctrl+Invio avvia la coda; Ctrl tenuto a parte, altrimenti i tasti arrivano tutti insieme e la finestra non li vede.
xdotool keydown ctrl sleep 0.2 key Return sleep 0.2 keyup ctrl
shot encoding 5
pkill -x stiva || true
