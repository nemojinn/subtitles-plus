#!/usr/bin/env python3
"""How much of each file every language has, in percent of the lines, for the table in the readme.

A line counts if the language's file has it in other words than the English. Some are meant to stay the same, such as
songs and names of shops: those are the ones that a translation which somebody has been through leaves as they are."""
from pathlib import Path

data = Path(__file__).resolve().parent.parent / "data"
# Every line of theirs has been looked at, all but the street.
WHOLE = ["es", "ru"]
FILES = {
    "Radio and podcasts": "subtitles.txt",
    "TV and phone": "tv.txt",
    "Police radio": "police.txt",
    "Street": "street.txt",
}


def lines(path):
    """Every text of a file by what stands before it: the clip, and its times or number."""
    clip, found = "", {}
    if path.exists():
        for line in path.read_text(encoding="utf-8-sig").splitlines():
            if line.startswith("@"):
                clip = line.split("\t")[0]
            elif line and not line.startswith("#"):
                parts = line.split("\t")
                key = (clip, *parts[:2]) if clip else parts[0]
                found[key] = parts[-1] if clip else "\t".join(parts[1:])
    return found


languages = sorted(d.name for d in data.iterdir() if (d / "names.txt").is_file())
print("file", *languages, sep="\t")
for title, file in FILES.items():
    english = lines(data / file)
    theirs = {language: lines(data / language / file) for language in languages}
    meant = {k for k, text in english.items() if any(theirs[whole].get(k) == text for whole in WHOLE)}
    row = []
    for language in languages:
        there = theirs[language]
        done = sum(k in there and (there[k] != text or k in meant) for k, text in english.items())
        row.append(f"{100 * done / len(english):.1f}")
    print(title, *row, sep="\t")
