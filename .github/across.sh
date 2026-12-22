#!/bin/sh
# Runs on two machines at once, a Linux one and a Mac, which send files to each other through the
# public servers. Both make the same test data, so each can check what arrives. The codes are
# guessable by anyone reading this, which is fine for test data only.
set -eu
me=$1
number=$(( ($2 * 10 + $3) % 90000 + 10000 ))
mkdir -p across/in across/out
cd across
python3 - <<'PY'
import os, random
random.seed(1)
open("out/one.bin", "wb").write(random.randbytes(20_000_000))
os.makedirs("out/folder/sub", exist_ok=True)
for i in range(40):
    open(f"out/folder/sub/{i} ü.bin", "wb").write(random.randbytes(random.randrange(100_000)))
PY

# turn NUMBER SENDER_OS WHAT SEND_PROGRAM RECEIVE_PROGRAM
turn() {
  code="$((number + $1))-crossover-clockwork"
  echo "== $3, $2 sends with $4, received with $5"
  if [ "$me" = "$2" ]; then
    case $4 in
      transfuse) ../transfuse send --code "$code" "out/$3" ;;
      wormhole) wormhole send --hide-progress --code "$code" "out/$3" ;;
    esac
  else
    case $5 in
      transfuse) (cd in && ../../transfuse receive -y "$code") ;;
      wormhole) (cd in && wormhole receive --hide-progress --accept-file "$code") ;;
    esac
    diff -r "in/$3" "out/$3"
    echo "same content"
    rm -r "in/$3"
  fi
}
turn 0 macOS one.bin transfuse transfuse
turn 1 Linux folder transfuse transfuse
turn 2 macOS folder transfuse wormhole
turn 3 Linux one.bin wormhole transfuse
