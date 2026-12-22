#!/bin/sh
# The sending computer: drags a file from Finder onto the window, and passes the code on. Films the screen.
# Usage: mac.sh APP FILE CHANNEL
set -eu
app=$1 file=$2 channel=$3
mark() { echo "$(python3 -c 'import time; print(time.time())') $1" | tee -a mac.marks; }
mkdir -p "$HOME/Films" && cp "$file" "$HOME/Films/"
name=$(basename "$file")
open "$app"; sleep 6
osascript <<A
tell application "Finder"
  close every window
  open folder "Films" of home
  set current view of front window to icon view
  set toolbar visible of front window to false
  set bounds of front window to {700, 80, 1000, 340}
  set position of item "$name" of front window to {150, 90}
end tell
tell application "System Events" to tell process "blood-transfusion"
  set position of window 1 to {60, 80}
  set frontmost to true
end tell
A
sleep 2
osascript -e 'tell application "System Events" to tell process "blood-transfusion" to get {position, size} of window 1' | tee mac.window
screencapture -x before.png
screencapture -v -x -V "${LENGTH:-90}" mac.mov &
film=$!
mark start
sleep 4
mark drag
cliclick -e 60 m:850,210 w:200 dd:850,210 w:100 dm:800,220 dm:600,260 dm:340,280 w:500 du:340,280
sleep 4
mark code
# The code goes to the other computer the way people do it: copied and sent.
cliclick -e 60 m:565,305 w:200 c:565,305; sleep 1
pbpaste > code.txt; cat code.txt
./transfuse send --code "$channel" --text "$(cat code.txt)"
mark told
wait $film
screencapture -x after.png
