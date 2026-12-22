# -*- coding: utf-8 -*-
# Thai Braille Studio for NVDA: the parts that need neither NVDA nor Windows (tested on their own).
# Copyright (C) มูลนิธิธรรมิกชนเพื่อคนตาบอดในประเทศไทย ในพระบรมราชูปถัมภ์. GPL-3.0-or-later.
from __future__ import annotations

import json
import os
import re
import time

EXE = "thai-braille-studio.exe"

# the common translations NVDA+Alt+G steps through (Thai grade with English grade), as in the program
CHOICES = (
	"sets/th-g2-ueb-g2", "sets/th-g1-ueb-g2", "sets/th-g2-ueb-g1", "sets/th-g2-ebae-g2",
	"sets/th-g1-ebae-g1", "th/g2", "th/g1", "th/g0",
)

PRINT_PAGE_MARKER = "[[หน้า %s]]"
RUNNING_HEAD_MARKER = "[[หัวกระดาษ %s]]"

THAI_DIGITS = {0x0E50 + i: ord("0") + i for i in range(10)}

# window classes whose caret the program can put back on a word: (kind, unit)
_SCINTILLA = ("Scintilla",)
_EDIT = ("Edit", "RichEditD2DPT", "RICHEDIT50W", "RichEdit20W", "RichEdit20A")


def next_print_page(before: str) -> str:
	"""The print page after the last [[หน้า n]] before the caret: "1" if none, Thai digits kept, a label that is
	not a number repeated (as the program's own rule)."""
	ms = re.findall(r"\[\[\s*(?:หน้าตาดี|หน้าอ้างอิงตาดี|หน้า|page|p)\s+([^\]\s]{1,12})\s*\]\]", before or "", re.I)
	if not ms:
		return "1"
	label = ms[-1]
	ascii_ = label.translate(THAI_DIGITS)
	digits = re.match(r"\d+", ascii_)
	if not digits:
		return label
	nxt = str(int(digits.group(0)) + 1)
	if any(0x0E50 <= ord(c) <= 0x0E59 for c in label):
		nxt = "".join(chr(0x0E50 + int(c)) for c in nxt)
	return nxt


def last_running_head(before: str) -> str:
	found = re.findall(r"\[\[\s*(?:หัวกระดาษ|header)([^\]\n]{0,80})\]\]", before or "", re.I)
	return found[-1].strip() if found else ""


def clean_head(value: str) -> str:
	return re.sub(r"[\[\]\r\n]+", " ", value or "").strip()[:80]


def clean_page(value: str) -> str:
	return re.sub(r"[\[\]\s]+", "", value or "")[:12]


def goto_spec(window_class: str, window: int, codepage: int | None, start: int | None) -> str | None:
	"""--goto for the program: how it puts the caret back in this window (None: it cannot, it tells the line)."""
	if start is None or not window:
		return None
	if window_class in _SCINTILLA:
		return "scintilla:%d:%s:%d" % (window, "utf8" if codepage == 65001 else "ansi", start)
	if window_class in _EDIT:
		return "edit:%d:utf16:%d" % (window, start)
	return None


def studio_args(file: str, name: str, goto: str | None) -> list[str]:
	args = ["--text", file, "--name", name or "ข้อความ"]
	if goto:
		args += ["--goto", goto]
	return args


def picked(text: str, most: int) -> str:
	s = "".join(" " if ord(c) < 32 else c for c in (text or "")).strip()[:most]
	return s if len(s) > 1 else ""


def window_name(title: str) -> str:
	"""A document name from a window title: "บันทึก.txt - Notepad" → "บันทึก.txt"."""
	t = (title or "").lstrip("*").strip()
	for sep in (" - Notepad++", " - Notepad", " – ", " - "):
		if sep in t:
			return t.split(sep)[0].strip() or t
	return t


def temp_text(text: str, folder: str, now: float | None = None) -> str:
	"""The text in a UTF-8 file for the program (texts older than a day cleared away). Line ends kept, so the
	program counts places as the editor does."""
	now = time.time() if now is None else now
	os.makedirs(folder, exist_ok=True)
	for n in os.listdir(folder):
		p = os.path.join(folder, n)
		try:
			if n.startswith("nvda-") and now - os.path.getmtime(p) > 86400:
				os.remove(p)
		except OSError:
			pass
	path = os.path.join(folder, "nvda-%d-%d.txt" % (os.getpid(), int(now * 1000)))
	with open(path, "w", encoding="utf-8", newline="") as f:
		f.write(text)
	return path


def settings_path(appdata: str) -> str:
	return os.path.join(appdata, "ThaiBrailleStudio", "settings.json")


def read_settings(path: str) -> dict:
	try:
		with open(path, encoding="utf-8") as f:
			v = json.load(f)
			return v if isinstance(v, dict) else {}
	except (OSError, ValueError):
		return {}


def next_rules(current: str) -> str:
	try:
		return CHOICES[(CHOICES.index(current) + 1) % len(CHOICES)]
	except ValueError:
		return CHOICES[0]


def set_rules(path: str, rules: str) -> None:
	"""The translation in the program's settings (every other setting kept as it is)."""
	v = read_settings(path)
	v["rules"] = rules
	os.makedirs(os.path.dirname(path), exist_ok=True)
	tmp = path + ".tmp"
	with open(tmp, "w", encoding="utf-8") as f:
		json.dump(v, f, ensure_ascii=False, indent=2)
	os.replace(tmp, path)


def describe(rules: str, install_dir: str | None) -> str:
	"""The rule set's description line from the installed rules, else its name."""
	if install_dir:
		try:
			with open(os.path.join(install_dir, "rules", rules + ".toml"), encoding="utf-8") as f:
				for line in f:
					m = re.match(r'\s*description\s*=\s*"(.*)"\s*$', line)
					if m:
						return m.group(1)
		except OSError:
			pass
	return rules
