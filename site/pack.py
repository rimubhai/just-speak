"""Puts the site together in target/site. Called by build.sh.

pack.py <version> <installers> <voice.wasm> <out>
"""
import html
import json
import re
import shutil
import sys
from pathlib import Path

version, installers, voice, public = sys.argv[1], *map(Path, sys.argv[2:])
here = Path(__file__).parent

if public.exists():
    shutil.rmtree(public)
shutil.copytree(here / "public", public, ignore=shutil.ignore_patterns(".DS_Store"))
shutil.copy(voice, public / "voice.wasm")
(public / "download").mkdir()
# Every Bolo looks here once a day for a newer one.
(public / "version.txt").write_text(version + "\n")
for name in ("Bolo.dmg", "Bolo-Setup.exe"):
    shutil.copy(installers / name, public / "download" / name)
notices = (here.parent / "THIRD-PARTY-NOTICES.md").read_text()
own = ("- **On this website:** the page hears with the same tinyasr and the same models, not changed: /voice.wasm is "
       "tinyasr as WebAssembly, and the browser gets the models from Hugging Face.")
head, *texts = notices.split("\n## ")
head = head.strip() + "\n" + own + "\n"
(public / "licenses.txt").write_text("\n## ".join([head, *texts]))


def rich(text):
    """The little Markdown that the notices have, as HTML."""
    text = html.escape(text, quote=False)
    text = re.sub(r"`([^`]+)`", r"<code>\1</code>", text)
    # "name (https://...)" becomes a link with that name; any other shows where it leads.
    text = re.sub(r"([\w.\- ]*?)((?:[A-Z][\w.\-]* )+[A-Z][\w.\-]*|[\w.\-]+) \((https://[^\s,)]+)([^)]*)\)",
                  lambda m: f'{m[1]}<a href="{m[3]}">{m[2]}</a>' + (f" ({m[4].strip(' ,')})" if m[4].strip(" ,") else ""), text)
    return text


def use(line):
    title, text = re.fullmatch(r"- \*\*(.+?):?\*\*:?,?\s*(.+)", line).groups()
    text = rich(text)
    return f"    <article><h3>{html.escape(title)}</h3><p>{text[0].upper() + text[1:]}</p></article>"


def license(text):
    title, _, body = text.partition("\n")
    return f"    <details><summary>{html.escape(title)}</summary><pre>{html.escape(body.strip(), quote=False)}</pre></details>"


uses = [use(line) for line in head.splitlines() if line.startswith("- ")]
if len(uses) != len(re.findall(r"^- ", head, re.M)) or len(texts) < 3:
    sys.exit("The notices were not read whole.")
for page, parts in {"index.html": {}, "licenses.html": {"@USES@": uses, "@TEXTS@": map(license, texts)}}.items():
    text = (public / page).read_text().replace("@VERSION@", version)
    for name, lines in parts.items():
        text = text.replace(name, "\n".join(lines))
    (public / page).write_text(text)

# The page offers the languages of the app, from the same place.
source = (here.parent / "src" / "languages.rs").read_text()
origin = re.search(r'FROM: &str = "([^"]+)"', source)[1]
one = r'File \{\s*name: "([^"]+)",\s*size: ([\d_]+),\s*sum:\s*"(\w+)",?\s*\}'


def file(match):
    return {"url": f"{origin}/{match[0]}.gz", "size": int(match[1]), "sum": match[2]}


files = [file(match) for match in re.findall(one, source.split("const FILES")[1])]
languages = [
    {"code": code, "name": name, "own": own, **files[int(at)]}
    for code, name, own, at in re.findall(r'^    l\("([^"]+)", "([^"]+)", "([^"]+)", (\d+)\),$', source, re.M)
]
count = int(re.search(r"ALL: \[Language; (\d+)\]", source)[1])
if len(languages) != count:
    sys.exit(f"{len(languages)} languages of {count} were read.")
quiet = file(re.search("QUIET: File = " + one, source).groups())
(public / "languages.json").write_text(json.dumps({"quiet": quiet, "languages": languages}, ensure_ascii=False))
