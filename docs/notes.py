"""Makes a few hundred made-up notes, so the pictures of the sky of notes show what it's for.  python docs/notes.py <empty folder>"""
import os, random, sys, time

OUT = sys.argv[1]
R = random.Random(41)
A = "Ash Bramble Cinder Dusk Ember Fallow Gull Hollow Iron Juniper Lantern Mire North Otter Pale Quarry Raven Salt Thistle Umber Willow Yarrow Amber Birch".split()
B = "haven ford gate reach moor fell wick mouth holm barrow mere stead".split()
FIRST = "Ada Bram Cora Dov Elsin Fenn Greta Hale Isolde Joss Kit Lorne Maren Nils Orla Pike Quill Runa Sorrel Tamsin Ulf Vera Wren Yara".split()
LAST = "Ashdown Brook Calder Dray Ember Fogg Garrow Hask Inkwell Keel Larch Marsh Nettle Oake Penhall Rook Stane Thorne Vale Wicker".split()
THINGS = "Lantern Key Map Compass Bell Ring Ledger Loom Anchor Mirror Needle Lens Horn Kettle Sail Clock".split()
BEASTS = "Mirefox Saltwing Duskhare Ironback Reedstalker Lanternfish Ashmoth Stonecrab Fogheron Thornback Glasseel Tidewolf".split()
SUBJECTS = {
    "Colour Studies": "Light Pigments Contrast Shadow Harmony Glazes Skin Metal Night Fog Value Edges".split(),
    "Printmaking": "Linocut Etching Screens Registration Ink Paper Woodcut Monotype Editions Halftone".split(),
    "Astronomy": "Orbits Spectra Eclipses Parallax Nebulae Tides Comets Seasons Telescopes Calendars".split(),
    "Typography": "Serifs Spacing Grids Hierarchy Numerals Rhythm Posters Signage Ligatures".split(),
}
notes = {}


def add(path, *words):
    notes.setdefault(path, " ".join(words))


for i in range(60):
    name = R.choice(A) + R.choice(B)
    add(f"World/Places/{name}.md", f"A {R.choice(['harbour', 'market town', 'mill village', 'mountain pass', 'salt works', 'ferry landing'])} on the", R.choice(["north coast", "old road", "river", "moor"]) + ".")
for i in range(95):
    add(f"World/Characters/{R.choice(FIRST)} {R.choice(LAST)}.md", f"A {R.choice(['ferryman', 'cartographer', 'smith', 'courier', 'glassmaker', 'keeper of bells', 'weaver', 'pilot'])} who never says", R.choice(["where they were.", "what it cost.", "no to a wager.", "goodbye."]))
for i in range(22):
    add(f"World/Factions/The {R.choice(A)} {R.choice(['Guild', 'Circle', 'Watch', 'Company', 'Assembly'])}.md", "They trade in favours and remember all of them.")
for b in BEASTS:
    add(f"World/Creatures/{b}.md", "Seen at dusk, mostly by people who were lost.")
for i in range(38):
    add(f"World/Items/The {R.choice(A)} {R.choice(THINGS)}.md", "It works once a year, and nobody agrees on the day.")
for i in range(34):
    year = R.randrange(40, 940)
    add(f"World/Events/The {R.choice(['Siege', 'Founding', 'Burning', 'Treaty', 'Flood', 'Long Winter', 'Crossing'])} of {R.choice(A)}{R.choice(B)}.md", f"---\nyear: {year}\n---\nIt is still argued about.")
for i in range(12):
    add(f"World/Cultures/The {R.choice(A)}folk.md", "They mark their doors with the colour of the season.")
for i in range(9):
    add(f"World/Beliefs/The {R.choice(['Quiet', 'Ninth', 'Turning', 'Salt', 'Open'])} {R.choice(['Hour', 'Door', 'Tide', 'Star'])}.md", "What is given to the sea comes back as weather.")
for s, parts in SUBJECTS.items():
    add(f"School/{s}.md", "Everything for this class.")
    for n, p in enumerate(parts):
        add(f"School/{s}/{n + 1:02} {p}.md", f"- [[{s}]]\n- {p} in practice, with two examples.")
for p in ["Lantern poster", "Harbour model", "Field recorder", "Type specimen", "Window garden", "Short film", "Bookbinding", "Star map", "Tide clock", "Print fair", "Moss wall", "Paper boats"]:
    add(f"Projects/{p}.md", "## To-dos\n- [ ] Make a first version\n- [x] Collect examples")
start = time.mktime((2026, 9, 1, 12, 0, 0, 0, 0, -1))
for d in range(70):
    add(time.strftime("Days/%Y-%m-%d.md", time.localtime(start + d * 86400)), "Worked on a little of everything.")

KIND = {"Places": "place", "Characters": "character", "Factions": "faction", "Creatures": "creature", "Items": "item", "Events": "event", "Cultures": "culture", "Beliefs": "belief"}
for p in notes:
    if p.startswith("World/"):
        kind = f"type: {KIND[p.split('/')[1]]}\n"
        notes[p] = "---\n" + kind + notes[p][4:] if notes[p].startswith("---\n") else f"---\n{kind}---\n{notes[p]}"
names = list(notes)
stem = lambda p: os.path.splitext(os.path.basename(p))[0]
by = {}
for n in names:
    by.setdefault(n.rsplit("/", 1)[0], []).append(n)
hubs = R.sample([n for n in names if n.startswith("World/")], 14)
for i, n in enumerate(names):
    links = set(R.sample(by[n.rsplit("/", 1)[0]], min(2, len(by[n.rsplit("/", 1)[0]]))))
    links.add(R.choice(hubs) if n.startswith("World/") else R.choice(names))
    if R.random() < 0.4:
        links.add(R.choice(names))
    links.discard(n)
    path = os.path.join(OUT, n)
    os.makedirs(os.path.dirname(path), exist_ok=True)
    text = notes[n]
    head, text = (text[: text.index("---\n", 4) + 4], text[text.index("---\n", 4) + 4:]) if text.startswith("---") else ("", text)
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write(f"{head}# {stem(n)}\n\n{text}\n\n" + "".join(f"- [[{stem(l)}]]\n" for l in sorted(links)))
    when = time.time() - 86400 * R.triangular(0, 640, 60)
    os.utime(path, (when, when))
print(len(names), "notes")
