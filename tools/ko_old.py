#!/usr/bin/env python3
"""Builds rules/ko/old.toml: the old Hangul letters (옛한글) of Unicode, written by 한국 점자 규정 (2024)
제19–25항 from the letters their names are made of. python3 tools/ko_old.py"""
import unicodedata as u, os
INIT = {"KIYEOK": "4", "NIEUN": "14", "TIKEUT": "24", "RIEUL": "5", "MIEUM": "15", "PIEUP": "45", "SIOS": "6", "IEUNG": "1245",
        "CIEUC": "46", "CHIEUCH": "56", "KHIEUKH": "124", "THIEUTH": "125", "PHIEUPH": "145", "HIEUH": "245",
        "PANSIOS": "46", "YESIEUNG": "145", "YEORINHIEUH": "245"}
FIN = {"KIYEOK": "1", "NIEUN": "25", "TIKEUT": "35", "RIEUL": "2", "MIEUM": "26", "PIEUP": "12", "SIOS": "3", "IEUNG": "2356",
       "CIEUC": "13", "CHIEUCH": "23", "KHIEUKH": "235", "THIEUTH": "236", "PHIEUPH": "256", "HIEUH": "356",
       "PANSIOS": "5-13", "YESIEUNG": "5-256", "YEORINHIEUH": "5-356"}
VOW = {"A": "126", "YA": "345", "EO": "234", "YEO": "156", "O": "136", "YO": "346", "U": "134", "YU": "146", "EU": "246", "I": "135",
       "AE": "1235", "YAE": "345-1235", "E": "1345", "YE": "34", "WA": "1236", "WAE": "1236-1235", "OE": "13456", "WEO": "1234",
       "WE": "1234-1235", "WI": "134-1235", "YI": "2456", "ARAEA": "3456"}
OLD_FIN = {"PANSIOS", "YESIEUNG", "YEORINHIEUH"}

def part(p, table, final):
    """A letter of a name, as cells; KAPYEOUN- (연서) adds 2356, SSANG- doubles."""
    if p.startswith("KAPYEOUN"):
        got = part(p[8:], table, final)
        if got is None: return None
        return got[0] + "-2356", True
    if p.startswith("SSANG") and p[5:] in table:
        c = table[p[5:]]
        return f"{c}-{c}", False
    if p in table:
        old = p in OLD_FIN
        c = table[p]
        return (c[2:] if c.startswith("5-") else c), old
    return None

rows = {}
ranges = list(range(0x1113, 0x1160)) + list(range(0xA960, 0xA97D)) + list(range(0x1176, 0x11A8)) + list(range(0xD7B0, 0xD7C7)) + list(range(0x11C3, 0x1200)) + list(range(0xD7CB, 0xD7FC))
for cp in ranges:
    try: name = u.name(chr(cp))
    except ValueError: continue
    kind, letters = name.split(" ", 2)[1], name.split(" ", 2)[2]
    if letters.endswith("FILLER"): continue
    parts = letters.split("-")
    if kind == "CHOSEONG":
        got = [part(p, INIT, False) for p in parts]
        if None in got: continue
        rows[cp] = "5-" + "-".join(g[0] for g in got)
    elif kind == "JONGSEONG":
        got = [part(p, FIN, True) for p in parts]
        if None in got: continue
        # finals in use today keep their own cells; an old final letter (or a final made with 연서) takes 5
        rows[cp] = "-".join(("5-" + c) if old else c for c, old in got)
    elif kind == "JUNGSEONG":
        if any(p not in VOW for p in parts): continue
        cells = "-".join(VOW[p] for p in parts)
        rows[cp] = ("5-" if "ARAEA" in parts else "456-") + cells
# 아래애 (ㆍ+ㅣ) is read as ㅐ (제25항)
rows[0x11A1] = "5-3456-1235"
out = ['# Old Hangul letters (옛한글) of Unicode, by 한국 점자 규정 (2024) 제19–25항: the old letter sign 5 before an',
       '# old consonant, 2356 after a consonant written with ㅇ under it (연서), the letters of a cluster written one',
       '# after the other (병서); old vowels 456 and their letters, 아래아 5-3456. Made by tools/ko_old.py from the',
       '# names of the letters.',
       'description = "ภาษาเกาหลี: อักษรโบราณ (옛한글)"', '', '[chars]']
for cp in sorted(rows):
    out.append(f'"\\u{cp:04x}" = "{rows[cp]}"  # {u.name(chr(cp))[7:]}')
open(os.path.join(os.path.dirname(__file__), "..", "rules", "ko", "old.toml"), "w").write("\n".join(out) + "\n")
print(len(rows), "letters")
