#!/bin/bash
# Makes the pictures and the film on the front page, from made-up notes only.  cargo build && bash docs/make.sh
cd "$(dirname "$0")/.." || exit 1
B="${BUILD:-debug}"; P=target/public
# play <name> <steps> <size>: the notes lie in $P/<name>/vault already
play() {
  mkdir -p "$P/$1/shots" "$P/$1/data"; printf '{"moved_in": true, "tour_due": false}' > "$P/$1/data/settings.json"
  ( cd "$P/$1" && timeout 200 "../../$B/bowerbird.exe" --vault vault --data data --size "$3" --look --run "../../../docs/$2" < /dev/null > out.txt ) || cat "$P/$1/out.txt"
}
rm -rf $P/film $P/sky $P/more; mkdir -p $P/film $P/sky/vault $P/more
for n in film more; do cp -r tests/example "$P/$n/vault"; cp -r tests/example-more/. "$P/$n/vault/"; done
python docs/notes.py $P/sky/vault
play film film.txt 1280x720; play sky sky.txt 1600x900; play more pictures.txt 1600x900
python - <<'END'
import cv2, glob
P = "target/public/"
take = {"home": "more/shots/home", "world": "more/shots/world", "flight": "more/shots/flight", "sounds": "more/shots/sounds", "trails": "sky/shots/sky-0",
        "city": "sky/shots/sky-2", "stijl": "sky/shots/sky-3", "stacks": "sky/shots/sky-4", "crystal": "sky/shots/sky-5", "islands": "sky/shots/sky-7"}
for to, at in take.items():
    cv2.imwrite(f"docs/{to}.webp", cv2.imread(f"{P}{at}.png"), [cv2.IMWRITE_WEBP_QUALITY, 90])
shots = [cv2.resize(cv2.imread(p), (960, 540), interpolation=cv2.INTER_AREA) for p in sorted(glob.glob(P + "film/shots/f*.png"))]
a = cv2.Animation(); a.frames = shots; a.durations = [110] * len(shots)
cv2.imwriteanimation("docs/film.webp", a, [cv2.IMWRITE_WEBP_QUALITY, 72])
print(len(take), "pictures, and a film of", len(shots))
END
python docs/social.py
