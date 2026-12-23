#!/bin/sh
# Rendert Ansichten der Demo parallel, höchstens vier Fenster gleichzeitig.
# Aufruf: tools/shots.sh <spotify-lite.exe> "ansicht|datei|weitere Optionen" …
exe=$1; shift; n=0
for s in "$@"; do
  IFS='|' read -r v f o <<X
$s
X
  timeout 40 "$exe" --demo --shot "$v" "shots/$f.png" $o & n=$((n+1)); [ $((n%4)) = 0 ] && wait
done; wait
