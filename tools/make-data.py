#!/usr/bin/env python3
"""Writes data/*.txt from two npm packages. Nothing is normalised or corrected.

  quran-json 3.1.2         surah names and the two translations
  open-quran-view 1.2.0    Arabic: Tanzil Uthmani 1.0.2, word by word (pack hafs-tanzil-604)

Usage: python3 -I tools/make-data.py <quran-json/dist> <hafs-tanzil-604/pack.zip> data
"""
import collections, json, pathlib, sys, zipfile

src, pack, out = map(pathlib.Path, sys.argv[1:4])
indonesian = json.loads((src / "quran_id.json").read_text(encoding="utf-8"))
english = json.loads((src / "quran_en.json").read_text(encoding="utf-8"))
words = collections.defaultdict(list)
with zipfile.ZipFile(pack) as z:
    for page in range(1, 605):
        for line in json.loads(z.read(f"pages/{page:03}.json"))["lines"]:
            for w in line.get("words", []):
                if w["charType"] == "word":
                    words[w["surah"], w["verse"]].append(w["text"])
assert len(words) == 6236

def lines(name, rows):
    rows = list(rows)
    for row in rows:
        assert "\n" not in row, row
    (out / name).write_text("\n".join(rows) + "\n", encoding="utf-8")

def translated(book):
    return (" ".join(v["translation"].split()) for s in book for v in s["verses"])

lines("arab.txt", (" ".join(words[k]) for k in sorted(words)))
lines("id.txt", translated(indonesian))
lines("en.txt", translated(english))
lines("surah.txt", ("\t".join([s["transliteration"], s["name"], s["translation"], e["translation"],
                               str(s["total_verses"])])
                    for s, e in zip(indonesian, english)))
