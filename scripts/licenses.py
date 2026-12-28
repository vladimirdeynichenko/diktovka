#!/usr/bin/env python3
"""Собирает THIRD-PARTY-LICENSES.txt: лицензии всего, что входит в готовую программу.

    python scripts/licenses.py <система, как у cargo --target> <файл>
"""
import json, os, re, subprocess, sys

target, out = sys.argv[1:3]
root = os.path.dirname(os.path.dirname(os.path.abspath(__file__)))
meta = json.loads(subprocess.run(
    ["cargo", "metadata", "--format-version", "1", "--locked", "--filter-platform", target],
    cwd=root, check=True, stdout=subprocess.PIPE).stdout)
nodes = {n["id"]: n for n in meta["resolve"]["nodes"]}
packages = {p["id"]: p for p in meta["packages"]}

# Только то, что попадает в программу: без зависимостей сборки и тестов.
used, queue = set(), [meta["resolve"]["root"]]
while queue:
    i = queue.pop()
    if i not in used:
        used.add(i)
        queue += [d["pkg"] for d in nodes[i]["deps"] if any(k["kind"] is None for k in d["dep_kinds"])]
used.discard(meta["resolve"]["root"])

NAME = re.compile(r"^(un)?licen[cs]e|^copying|^copyright|^notice|^(ofl|ufl)\b|[-_]licen[cs]e", re.I)


def read(path):
    with open(path, encoding="utf-8", errors="replace") as f:
        return "\n".join(line.rstrip() for line in f.read().replace("\r\n", "\n").strip().split("\n"))


def texts(folder):
    for d, dirs, files in os.walk(folder):
        dirs[:] = sorted(x for x in dirs if x not in ("target", ".git", "tests", "examples", "benches"))
        for f in sorted(files):
            if NAME.search(f) and os.path.splitext(f)[1].lower() not in (".rs", ".toml", ".json", ".py", ".html"):
                yield read(os.path.join(d, f))


MIT = """Permission is hereby granted, free of charge, to any person obtaining a copy
of this software and associated documentation files (the "Software"), to deal
in the Software without restriction, including without limitation the rights
to use, copy, modify, merge, publish, distribute, sublicense, and/or sell
copies of the Software, and to permit persons to whom the Software is
furnished to do so, subject to the following conditions:

The above copyright notice and this permission notice shall be included in all
copies or substantial portions of the Software.

THE SOFTWARE IS PROVIDED "AS IS", WITHOUT WARRANTY OF ANY KIND, EXPRESS OR
IMPLIED, INCLUDING BUT NOT LIMITED TO THE WARRANTIES OF MERCHANTABILITY,
FITNESS FOR A PARTICULAR PURPOSE AND NONINFRINGEMENT. IN NO EVENT SHALL THE
AUTHORS OR COPYRIGHT HOLDERS BE LIABLE FOR ANY CLAIM, DAMAGES OR OTHER
LIABILITY, WHETHER IN AN ACTION OF CONTRACT, TORT OR OTHERWISE, ARISING FROM,
OUT OF OR IN CONNECTION WITH THE SOFTWARE OR THE USE OR OTHER DEALINGS IN THE
SOFTWARE."""

listing, by_text, bare = [], {}, []
for p in sorted((packages[i] for i in used), key=lambda p: (p["name"], p["version"])):
    title = f'{p["name"]} {p["version"]}'
    listing.append(f'{title} — {p["license"] or "см. текст / see text"} — {p["repository"] or "crates.io/crates/" + p["name"]}')
    found = list(dict.fromkeys(texts(os.path.dirname(p["manifest_path"]))))
    for t in found:
        by_text.setdefault(t, []).append(title)
    if not found:
        bare.append(p)

apache = next(t for t in by_text if "Apache License" in t[:200] and "END OF TERMS" in t)
bsl = next((t for t in by_text if "Boost Software License" in t[:100]), None)
for p in bare:  # автор не положил текст в пакет: берём общий текст его лицензии
    title, kind = f'{p["name"]} {p["version"]}', p["license"] or ""
    if "MIT" in kind:
        who = ", ".join(re.sub(r"\s*<[^>]*>", "", a) for a in p["authors"]) or f'the {p["name"]} authors'
        by_text.setdefault(f"MIT License\n\nCopyright (c) {who}\n\n{MIT}", []).append(title)
    elif "Apache-2.0" in kind:
        by_text[apache].append(title)
    elif "BSL-1.0" in kind and bsl:
        by_text[bsl].append(title)
    elif "CC0" not in kind:
        sys.exit(f"Нет текста лицензии: {title} ({kind})")

line = "=" * 78
parts = [f"""Diktovka includes the components listed below.
Diktovka itself is licensed under GPL-3.0-or-later (see LICENSE).
Source code: https://github.com/vladimirdeynichenko/diktovka

MODELS

Speech recognition (en-ru-uk.tzf, tinypar.tpar) — tinyasr, GPL-3.0-or-later
  https://github.com/dkaraush/tinyasr
  Trained primarily on YODAS v3 (ESPnet), CC BY 3.0:
  https://huggingface.co/datasets/espnet/yodas3
Voice activity detection (silero_vad.onnx) — Silero VAD, MIT, text below
  https://github.com/snakers4/silero-vad
Translation (translate/) — Mozilla Firefox Translations models, MPL-2.0
  Files: https://github.com/vladimirdeynichenko/diktovka-models
  License: https://mozilla.org/MPL/2.0/

LIBRARIES
""", *listing, "Rust standard library — MIT OR Apache-2.0 — https://github.com/rust-lang/rust",
    f"\n{line}\nSilero VAD\n{line}\n\nMIT License\n\nCopyright (c) 2020-present Silero Team\n\n{MIT}"]
for t, names in sorted(by_text.items(), key=lambda x: x[1][0]):
    parts.append(f"\n{line}\n{', '.join(dict.fromkeys(names))}\n{line}\n\n{t}")
with open(out, "w", encoding="utf-8", newline="\n") as f:
    f.write("\n".join(parts) + "\n")
print(f"{out}: {len(used)}")
