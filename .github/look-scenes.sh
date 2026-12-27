# The screens, sourced by look.sh. Coordinates are inside the window's frame.
if want editor; then scene editor 1100 760 -- "$H1"; shot editor; at 733 270; raw editor-hover; fi
if want empty; then
    scene empty 1100 760; shot empty
    click 230 64; shot queue-empty
    click 172 128; shot completed-empty
fi
if want queue; then
    scene queue 1100 760 -- "$H1" "$videos/Interview.mp4" "$videos/Concert.mp4"; shot queue 3
    at 500 330; raw queue-hover
    click 784 128; raw change-preset; xdotool key Escape; sleep 0.5
    combo Return; shot encoding 4
    click 154 64; shot encoding-file
    click 1044 730; shot paused
    click 45 675; shot encoding-log
    click 951 730; shot stop
    xdotool key Escape; sleep 0.5
    click 1077 17; shot quit
fi
if want tracks; then
    scene tracks 1100 760 queue=waiting; click 230 64; click 300 200; shot tracks
    click 1057 192; shot undo
fi
if want done; then scene done 1100 760 queue=done; click 230 64; click 172 128; shot completed; click 780 128; shot cleared; fi
if want refused; then scene refused 1100 760 -- "$H1" "$videos/Notes.txt" "$videos/Shopping list.txt"; shot refused 3; fi
if want failed; then scene failed 1100 760 -- "$videos/Notes.txt"; shot failed 2; click 52 206; shot failed-details; fi
if want many; then scene many 1100 760 -- "$videos/Festival.mkv"; shot many; click 925 728; shot toast; fi
if want sound; then scene sound 1100 760 -- "$videos/Song.flac"; shot sound; fi
if want finished; then
    scene finished 1100 760 -- "$videos/Song.flac"; click 77 268; combo Return; sleep 6; shot finished
    click 154 64; shot finished-file
    click 45 675; shot finished-log
    at 40 598; xdotool mousedown 1; at 200 612; at 300 640; xdotool mouseup 1; raw log-selected
fi
if want hints; then
    long="$videos/A name that is much longer than the card beside the settings can ever show 1080p.mp4"
    cp "$H1" "$long"
    scene hints 1100 1000 customize -- "$long"
    at 150 137; raw hint-name 1.5
    at 150 160; raw hint-path 1.5
    at 200 965; raw hint-destination 1.5
    click 480 552; click 660 866; xdotool type -- "-x 1"; at 660 866; xdotool click 3; raw field-menu; xdotool key Escape; sleep 0.5
    click 700 742; xdotool key shift+Tab; sleep 0.3; xdotool key Tab; raw number-tab
    xdotool key 3; xdotool key 0; xdotool key Up; raw number-typed
fi
if want options; then scene options 1100 760 -- "$H1"; click 1043 64; shot options; fi
if want customize; then
    scene customize 1100 1000 customize -- "$H1"; shot output
    click 480 552; shot video
    click 540 552; shot audio
    click 598 552; shot filters
fi
if want svt; then scene svt 1100 1200 customize encode=svt -- "$H1"; click 480 552; shot svt; fi
if want size; then scene size 1100 1000 customize encode=size -- "$H1"; shot output-custom; click 480 552; shot size; fi
if want bitrate; then scene bitrate 1100 1000 customize encode=bitrate; click 480 552; shot bitrate; fi
if want crop; then scene crop 1100 1200 customize encode=crop -- "$H1"; click 598 552; shot crop; fi
if want mp3; then scene mp3 1100 1000 customize encode=mp3 -- "$H1"; shot mp3; click 540 552; shot mp3-audio; fi
if want mine; then scene mine 1100 1100 customize mine -- "$H1"; shot mine
    click 612 693; raw format-list; xdotool key Escape; sleep 0.5
    click 955 644; shot save-as; xdotool key Escape; sleep 0.5
    click 1038 644; raw more; xdotool key Escape; sleep 0.5
    at 540 270; raw mine-hover; at 612 693; raw combo-hover
fi
if want min; then
    scene min 900 600 -- "$H1"; shot min
    at 150 137; raw hint-none 1.5
    click 104 228; shot min-tracks
    click 230 64; shot min-queue
fi
if want min-many; then scene min-many 900 600 customize -- "$videos/Festival.mkv"; shot min-many; wheel 450 300 8; shot min-many-low; fi
if want wide; then scene wide 1600 900 -- "$videos/Festival.mkv"; shot wide; fi
if want zoom; then scene zoom 1300 950 zoom=1.25 customize -- "$H1"; shot zoom; fi
if want setup; then
    kept="$STIVA_FFDIR"; unset STIVA_FFDIR
    mkdir -p /tmp/nopath; ln -sf "$(command -v fc-match)" /tmp/nopath/fc-match
    ENVV="PATH=/tmp/nopath" scene setup-none 1100 760; shot setup-none
    mkdir -p /tmp/ffpath; ln -sf "$kept/ffmpeg" "$kept/ffprobe" /tmp/ffpath/
    ENVV="PATH=/tmp/ffpath:/tmp/nopath" scene setup-found 1100 760; shot setup-found
    export STIVA_FFDIR="$kept"
fi
if want ask; then
    echo x > "$videos/Stiva/Holiday clip 1080p.mp4"
    scene ask 1100 760 exists=Ask -- "$H1"
    combo Return; shot ask 2
fi
