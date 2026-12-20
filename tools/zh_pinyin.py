#!/usr/bin/env python3
"""Builds data/zh/pinyin.tsv.gz from pypinyin's data (MIT): phrases and characters with their pinyin, tones as
numbers (5 for the neutral tone).  python3 tools/zh_pinyin.py <pypinyin source folder>"""
import gzip, json, sys, unicodedata, os

src = sys.argv[1]
TONE = {"\u0304": "1", "\u0301": "2", "\u030c": "3", "\u0300": "4"}

def numbered(s):
    d = unicodedata.normalize("NFD", s)
    tone = "5"
    out = ""
    for ch in d:
        if ch in TONE: tone = TONE[ch]
        elif ch == "\u0308": out += "v"          # ü
        else: out += ch
    out = unicodedata.normalize("NFC", out).lower().replace("ü", "v")
    return out + tone

phrases = json.load(open(os.path.join(src, "pypinyin", "phrases_dict.json"), encoding="utf-8"))
chars = json.load(open(os.path.join(src, "pypinyin", "pinyin_dict.json"), encoding="utf-8"))
lines = []
for k, v in sorted(chars.items(), key=lambda x: int(x[0])):
    lines.append(f"{chr(int(k))}\t{' '.join(numbered(r) for r in v.split(','))}")
for w, ps in sorted(phrases.items()):
    if len(w) < 2: continue
    lines.append(f"{w}\t{' '.join(numbered(p[0]) for p in ps)}")
data = ("\n".join(lines) + "\n").encode("utf-8")
with gzip.GzipFile(os.path.join(os.path.dirname(__file__), "..", "data", "zh", "pinyin.tsv.gz"), "wb", mtime=0) as f:
    f.write(data)
print(len(chars), "characters,", sum(1 for w in phrases if len(w) >= 2), "phrases,", len(data), "bytes")

# words for 分词连写, with their frequencies: jieba's dictionary (MIT), words seen 5 times or more and every
# single character.  python3 tools/zh_pinyin.py <pypinyin folder> <jieba folder>
if len(sys.argv) > 2:
    import re
    han = re.compile(r"^[\u3400-\u4dbf\u4e00-\u9fff\uf900-\ufaff〇]+$")
    rows = []
    for l in open(os.path.join(sys.argv[2], "jieba", "dict.txt"), encoding="utf-8"):
        w, f, *_ = l.split()
        if han.match(w) and (int(f) >= 5 or len(w) == 1): rows.append(f"{w}\t{f}")
    data = ("\n".join(rows) + "\n").encode("utf-8")
    with gzip.GzipFile(os.path.join(os.path.dirname(__file__), "..", "data", "zh", "words.tsv.gz"), "wb", mtime=0) as f:
        f.write(data)
    print(len(rows), "words")
