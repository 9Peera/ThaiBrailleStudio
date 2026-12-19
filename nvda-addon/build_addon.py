# -*- coding: utf-8 -*-
"""Builds thaiBrailleStudio-<version>.nvda-addon (standard library only): python build_addon.py --out dist"""
from __future__ import annotations

import argparse
import ast
import html
import os
import re
import struct
import sys
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
ADDON = os.path.join(HERE, "addon")


def version() -> str:
	with open(os.path.join(ADDON, "manifest.ini"), encoding="utf-8") as f:
		return re.search(r"^version\s*=\s*(\S+)", f.read(), re.M).group(1)


def parse_po(path: str) -> dict[str, str]:
	"""Minimal .po reader (msgid/msgstr with continuation lines; no plurals or contexts)."""
	entries, msgid, msgstr, cur = {}, None, None, None
	with open(path, encoding="utf-8") as f:
		for raw in f:
			line = raw.strip()
			if not line or line.startswith("#"):
				continue
			if line.startswith("msgid "):
				if msgid is not None:
					entries[msgid] = msgstr
				msgid, msgstr, cur = ast.literal_eval(line[6:]), "", "id"
			elif line.startswith("msgstr "):
				msgstr, cur = ast.literal_eval(line[7:]), "str"
			elif line.startswith('"'):
				if cur == "id":
					msgid += ast.literal_eval(line)
				else:
					msgstr += ast.literal_eval(line)
	if msgid is not None:
		entries[msgid] = msgstr
	return entries


def mo(entries: dict[str, str]) -> bytes:
	"""GNU .mo (the layout of CPython's Tools/i18n/msgfmt.py)."""
	keys = sorted(k for k, v in entries.items() if v or k == "")
	ids = strs = b""
	offsets = []
	for k in keys:
		kb, vb = k.encode("utf-8"), entries[k].encode("utf-8")
		offsets.append((len(ids), len(kb), len(strs), len(vb)))
		ids += kb + b"\0"
		strs += vb + b"\0"
	n = len(keys)
	keystart = 7 * 4 + 16 * n
	valuestart = keystart + len(ids)
	ko, vo = [], []
	for o1, l1, o2, l2 in offsets:
		ko += [l1, o1 + keystart]
		vo += [l2, o2 + valuestart]
	out = struct.pack("Iiiiiii", 0x950412DE, 0, n, 7 * 4, 7 * 4 + n * 8, 0, 0)
	return out + struct.pack("%di" % len(ko), *ko) + struct.pack("%di" % len(vo), *vo) + ids + strs


def markdown_to_html(md: str, title: str, lang: str) -> str:
	"""Headings, paragraphs, - lists, `code`, **bold**."""
	def inline(s: str) -> str:
		s = html.escape(s)
		s = re.sub(r"`([^`]+)`", r"<code>\1</code>", s)
		return re.sub(r"\*\*([^*]+)\*\*", r"<strong>\1</strong>", s)
	out, in_list, para = [], False, []
	def flush():
		nonlocal para
		if para:
			out.append("<p>" + inline(" ".join(para)) + "</p>")
			para = []
	for line in md.splitlines():
		m = re.match(r"^(#{1,4})\s+(.*)", line)
		if m or not line.strip() or re.match(r"^\s*[-*]\s+", line):
			flush()
		if m:
			if in_list:
				out.append("</ul>"); in_list = False
			out.append("<h%d>%s</h%d>" % (len(m.group(1)), inline(m.group(2)), len(m.group(1))))
		elif re.match(r"^\s*[-*]\s+", line):
			if not in_list:
				out.append("<ul>"); in_list = True
			out.append("<li>" + inline(re.sub(r"^\s*[-*]\s+", "", line)) + "</li>")
		elif not line.strip():
			if in_list:
				out.append("</ul>"); in_list = False
		else:
			para.append(line.strip())
	flush()
	if in_list:
		out.append("</ul>")
	return ('<!DOCTYPE html>\n<html lang="%s"><head><meta charset="utf-8"><title>%s</title></head><body>\n%s\n</body></html>\n'
		% (lang, html.escape(title), "\n".join(out)))


def build(out_dir: str) -> str:
	os.makedirs(out_dir, exist_ok=True)
	target = os.path.join(out_dir, "thaiBrailleStudio-%s.nvda-addon" % version())
	with zipfile.ZipFile(target, "w", zipfile.ZIP_DEFLATED) as z:
		for root, dirs, files in os.walk(ADDON):
			dirs[:] = [d for d in dirs if d != "__pycache__"]
			for name in files:
				full = os.path.join(root, name)
				rel = os.path.relpath(full, ADDON).replace(os.sep, "/")
				if name.endswith(".pyc") or name.endswith(".mo") or name.endswith(".html"):
					continue
				if name.endswith(".po"):
					z.writestr(rel[:-3] + ".mo", mo(parse_po(full)))
				elif name == "readme.md" and rel.startswith("doc/"):
					with open(full, encoding="utf-8") as f:
						z.writestr(rel[:-3] + ".html", markdown_to_html(f.read(), "Thai Braille Studio", rel.split("/")[1]))
				else:
					z.write(full, rel)
	return target


if __name__ == "__main__":
	ap = argparse.ArgumentParser()
	ap.add_argument("--out", default=os.path.join(HERE, "..", "dist"))
	path = build(ap.parse_args().out)
	print("built", path, os.path.getsize(path), "bytes")
	sys.exit(0)
