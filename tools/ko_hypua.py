#!/usr/bin/env python3
"""Builds data/ko/hypua.tsv.gz: each Hanyang PUA character (old Hangul in HWP documents, U+E0BC–U+F8F7) as
Unicode conjoining jamo, from hypua2jamo (mete0r, LGPLv3+). python3 tools/ko_hypua.py (with hypua2jamo
installed)"""
import gzip, os
from hypua2jamo import translate
rows = []
for cp in range(0xE0BC, 0xF8F8):
    j = translate(chr(cp))
    if j and j != chr(cp):
        rows.append("%04X\t%s" % (cp, " ".join("%04X" % ord(c) for c in j)))
data = ("\n".join(rows) + "\n").encode()
with gzip.GzipFile(os.path.join(os.path.dirname(__file__), "..", "data", "ko", "hypua.tsv.gz"), "wb", mtime=0) as f:
    f.write(data)
print(len(rows), "characters,", len(data), "bytes")
