#!/bin/bash
# The screen tests anybody can run: each step file is played in the app without a window, on a copy of the made-up notes in ../example.
#   cargo build && bash tests/public/run.sh            all of them
#   bash tests/public/run.sh menu world                only these
# Pictures of what was on the screen are left in target/public/<name>/shots. Each takes a few seconds with a graphics chip, and a few
# minutes without one.
cd "$(dirname "$0")"; HERE="$(pwd)"; OUT="$HERE/../../target/public"; EXE="$HERE/../../target/${BUILD:-debug}/bowerbird.exe"
[ -x "$EXE" ] || { echo "Build it first: cargo build"; exit 1; }
[ $# = 0 ] && set -- $(ls "$HERE"/*.txt | xargs -n1 basename | sed 's/\.txt$//')
one() {
  w="$OUT/$1"; rm -rf "$w"; mkdir -p "$w/shots" "$w/data"; cp -r "$HERE/../example" "$w/vault"; cp -r "$HERE/../example-more/." "$w/vault/"
  printf '{"moved_in": true, "tour_due": false}' > "$w/data/settings.json"
  ( cd "$w" && timeout "${SECS:-900}" "$EXE" --vault vault --data data --size 1600x900 --look --run "$HERE/$1.txt" < /dev/null > out.txt 2>&1 )
  if [ $? = 0 ] && ! grep -q FAIL "$w/out.txt"; then echo "$1: good"; else echo "$1: WRONG"; grep -m3 -A1 FAIL "$w/out.txt" || tail -5 "$w/out.txt"; return 1; fi
}
# They don't need each other, so they run side by side.
all=(); for name in "$@"; do one "$name" & all+=($!); done
wrong=0; for p in "${all[@]}"; do wait "$p" || wrong=1; done
exit $wrong
