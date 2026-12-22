#!/bin/sh
# The receiving computer: waits for the code, types it, and saves the file. Films the screen.
set -eu
Xvfb :9 -screen 0 1120x940x24 -noreset >/dev/null 2>&1 &
export DISPLAY=:9 XCURSOR_THEME=Adwaita XCURSOR_SIZE=40 XCURSOR_PATH=/usr/share/icons
unset WAYLAND_DISPLAY || true
sleep 2
echo "Xft.dpi: 192" | xrdb -merge
"$APP" >app.log 2>&1 &
sleep 6
xdotool mousemove 560 700
date +%s.%N > linux.start
ffmpeg -loglevel error -y -f x11grab -framerate 30 -video_size 1120x940 -i :9 -t "${LENGTH:-150}" -c:v libx264 -crf 10 -preset ultrafast linux.mkv &
film=$!
glide() { python3 - "$1" "$2" <<'P'
import subprocess, sys, time
x1, y1 = map(int, sys.argv[1:])
at = dict(p.split(":") for p in subprocess.check_output(["xdotool", "getmouselocation"], text=True).split())
x0, y0 = int(at["x"]), int(at["y"])
for i in range(1, 31):
    t = i / 30; t = t * t * (3 - 2 * t)
    subprocess.run(["xdotool", "mousemove", str(round(x0 + (x1 - x0) * t)), str(round(y0 + (y1 - y0) * t))])
    time.sleep(0.016)
P
}
mark() { echo "$(date +%s.%N) $1" | tee -a linux.marks; }
code=$(sh -c "$GET_CODE")
sleep 1
glide 230 190; mark tab; xdotool click 1; sleep 0.9
mark type; xdotool type --delay 85 "$code"; sleep 0.7
glide 944 406; mark receive; xdotool click 1; sleep 1
glide 130 840
sleep "${LOOK:-5}"; mark save; xdotool click 1; sleep 0.5
glide 700 840
wait $film
kill %1 2>/dev/null || true
