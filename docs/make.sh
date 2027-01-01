#!/bin/bash
# Makes the pictures and the film on the front page, from the made-up notes in tests/example.  cargo build && bash docs/make.sh
cd "$(dirname "$0")/.."; bash tests/public/run.sh menu world tools || exit 1
cp target/public/menu/shots/home.png target/public/menu/shots/world.png docs/; cp target/public/world/shots/{knows,sky,flight}.png target/public/tools/shots/kerning.png docs/
W=target/public/film; rm -rf "$W"; mkdir -p "$W/shots" "$W/data"; cp -r tests/example "$W/vault"; cp -r tests/example-more/. "$W/vault/"; printf '{"moved_in": true, "tour_due": false}' > "$W/data/settings.json"
( cd "$W" && timeout 200 ../../${BUILD:-debug}/bowerbird.exe --vault vault --data data --size 1280x720 --look --run ../../../docs/film.txt < /dev/null > out.txt )
python -c "
import cv2, glob
shots = [cv2.resize(cv2.imread(p), (960, 540), interpolation=cv2.INTER_AREA) for p in sorted(glob.glob('target/public/film/shots/f*.png'))]
a = cv2.Animation(); a.frames = shots; a.durations = [110] * len(shots)
cv2.imwriteanimation('docs/film.webp', a, [cv2.IMWRITE_WEBP_QUALITY, 72])
print(len(shots), 'pictures')
"
