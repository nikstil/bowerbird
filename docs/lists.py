"""Writes TOOLS.md and KEYS.md from the source, so they say what the app really has.  python docs/lists.py"""
import os, re

os.chdir(os.path.join(os.path.dirname(os.path.abspath(__file__)), ".."))
read = lambda p: open(p, encoding="utf-8").read()


def write(path, text):
    with open(path, "w", encoding="utf-8", newline="\n") as f:
        f.write(text.rstrip() + "\n")
    print(path)


# ---------- The tools, in the groups the app shows them in ----------
src = read("src/tools.rs")
said = r'"((?:[^"\\]|\\.)*)"'
tool = re.compile(r"\(\s*" + r",\s*".join([said, said, said, said, r"(\d+)", said]) + r",?\s*\)", re.S)
body = src[src.index("pub const ALL"):]
tools = {m[1]: (m[2], m[6]) for m in tool.finditer(body[: body.index("\n];")])}
groups = re.findall(r'name: "([^"]+)",\s*icon: "[^"]+",\s*keys: &\[(.*?)\]', read("src/groups.rs"), re.S)
left = set(tools)
out = ["# Every tool", "", f"All {len(tools)} tools, in the groups of the section Tools. The search finds each of them by name.", ""]
for name, keys in groups:
    rows = []
    for key in re.findall(r'"([^"]+)"', keys):
        key = key.split(":")[0]
        if key in left:
            left.discard(key)
            rows.append("| **%s** | %s |" % tools[key])
    if rows:
        out += [f"## {name}", "", "| Tool | What it does |", "|---|---|", *rows, ""]
if left:
    out += ["## Others", "", "| Tool | What it does |", "|---|---|", *["| **%s** | %s |" % tools[k] for k in tools if k in left], ""]
write("docs/TOOLS.md", "\n".join(out))

# ---------- The keys and buttons ----------
src = read("src/keys.rs")
body = src[src.index("const KEYS"):]
body = body[: body.index("\n];")]
row = re.compile(r"\(\s*&\[([^\]]*)\],\s*" + said + r",\s*" + said + r",?\s*\)", re.S)
part = re.compile(r"\(\s*" + said + r",\s*&\[(.*?)\n?\s*\],?\s*\),?(?=\s*(?:\(|$))", re.S)
# These two stand for a whole row of keys.
SPAN = {("1", "9"): "1 to 9", ("1", "8"): "1 to 8"}
out = ["# Keys and buttons", "", "The app shows this list too: press **?**, or **Keys** in Settings. It begins with whatever you have in your hand.", "",
       "The second column is a PlayStation controller. On an Xbox controller ✕ is A, ○ is B, □ is X and △ is Y.", ""]
spots = [m for m in re.finditer(r'\(\s*' + said + r',\s*&\[\s*\(&\[', body)]
for i, m in enumerate(spots):
    text = body[m.start(): spots[i + 1].start() if i + 1 < len(spots) else len(body)]
    rows = []
    for keys, pad, what in row.findall(text):
        keys = [k.replace('\\"', '"').replace("\\\\", "\\") for k in re.findall(said, keys)]
        if tuple(keys) in SPAN:
            shown = SPAN[tuple(keys)]
        elif any(k in ("Ctrl", "Shift", "Alt", "Win", "Hold") for k in keys):
            shown = " + ".join(keys)
        else:
            shown = " ".join(keys)
        rows.append("| %s | %s | %s |" % (shown.replace("|", "\\|"), pad, what))
    out += [f"## {m[1]}", "", "| Keys | Controller | What it does |", "|---|---|---|", *rows, ""]
write("docs/KEYS.md", "\n".join(out))
