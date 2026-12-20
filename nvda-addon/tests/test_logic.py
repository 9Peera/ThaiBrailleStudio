# -*- coding: utf-8 -*-
import gettext
import io
import os
import sys
import tempfile
import unittest
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
sys.path.insert(0, os.path.join(HERE, "..", "addon", "globalPlugins", "thaiBrailleStudio"))
sys.path.insert(0, os.path.join(HERE, ".."))
import logic  # noqa: E402
import build_addon  # noqa: E402


class Logic(unittest.TestCase):
	def test_print_pages(self):
		self.assertEqual(logic.next_print_page(""), "1")
		self.assertEqual(logic.next_print_page("ก [[หน้า 9]] ข"), "10")
		self.assertEqual(logic.next_print_page("[[หน้า ๑๒]]"), "๑๓")
		self.assertEqual(logic.next_print_page("[[หน้า 3]] [[หน้า ก]]"), "ก")
		self.assertEqual(logic.clean_page(" 1 2]"), "12")

	def test_heads(self):
		self.assertEqual(logic.last_running_head("[[หัวกระดาษ บทที่ 1]] x [[หัวกระดาษ บทที่ 2]]"), "บทที่ 2")
		self.assertEqual(logic.clean_head("a]]\nb"), "a b")

	def test_goto(self):
		self.assertEqual(logic.goto_spec("Scintilla", 5, 65001, 10), "scintilla:5:utf8:10")
		self.assertEqual(logic.goto_spec("Scintilla", 5, 874, 10), "scintilla:5:ansi:10")
		self.assertEqual(logic.goto_spec("Edit", 7, None, 3), "edit:7:utf16:3")
		self.assertIsNone(logic.goto_spec("Chrome_RenderWidgetHostHWND", 7, None, 3))
		self.assertIsNone(logic.goto_spec("Edit", 7, None, None))
		self.assertEqual(logic.studio_args("a.txt", "", None), ["--text", "a.txt", "--name", "ข้อความ"])
		self.assertEqual(logic.window_name("*บันทึก.txt - Notepad++"), "บันทึก.txt")
		self.assertEqual(logic.picked(" ตา\r\n", 60), "ตา")

	def test_temp_and_rules(self):
		with tempfile.TemporaryDirectory() as d:
			old = os.path.join(d, "nvda-1-1.txt")
			open(old, "w").close()
			os.utime(old, (0, 0))
			p = logic.temp_text("ก\r\nข", d, now=200000)
			with open(p, "rb") as f:
				self.assertEqual(f.read(), "ก\r\nข".encode("utf-8"))
			self.assertFalse(os.path.exists(old))
			s = logic.settings_path(d)
			logic.set_rules(s, logic.next_rules(""))
			v = logic.read_settings(s)
			self.assertEqual(v["rules"], logic.CHOICES[0])
			v["cells"] = 32
			with open(s, "w", encoding="utf-8") as f:
				import json
				json.dump(v, f)
			logic.set_rules(s, logic.next_rules(v["rules"]))
			self.assertEqual(logic.read_settings(s), {"rules": logic.CHOICES[1], "cells": 32})
			self.assertEqual(logic.next_rules(logic.CHOICES[-1]), logic.CHOICES[0])
			os.makedirs(os.path.join(d, "rules", "th"))
			with open(os.path.join(d, "rules", "th", "g1.toml"), "w", encoding="utf-8") as f:
				f.write('name = "x"\ndescription = "ไทยระดับ 1"\n')
			self.assertEqual(logic.describe("th/g1", d), "ไทยระดับ 1")
			self.assertEqual(logic.describe("th/g2", d), "th/g2")


class Build(unittest.TestCase):
	def test_package(self):
		with tempfile.TemporaryDirectory() as d:
			z = zipfile.ZipFile(build_addon.build(d))
			names = z.namelist()
			for n in ("manifest.ini", "globalPlugins/thaiBrailleStudio/__init__.py", "globalPlugins/thaiBrailleStudio/logic.py",
					"locale/th/LC_MESSAGES/nvda.mo", "doc/th/readme.html", "doc/en/readme.html"):
				self.assertIn(n, names)
			t = gettext.GNUTranslations(io.BytesIO(z.read("locale/th/LC_MESSAGES/nvda.mo")))
			self.assertEqual(t.gettext("Running head"), "หัวกระดาษ")
			self.assertIn("<li>", z.read("doc/th/readme.html").decode("utf-8"))

	def test_every_string_translated(self):
		import re
		src = open(os.path.join(HERE, "..", "addon", "globalPlugins", "thaiBrailleStudio", "__init__.py"), encoding="utf-8").read()
		po = build_addon.parse_po(os.path.join(HERE, "..", "addon", "locale", "th", "LC_MESSAGES", "nvda.po"))
		for s in set(re.findall(r'_\("((?:[^"\\]|\\.)*)"\)', src)):
			self.assertTrue(po.get(s), s)


if __name__ == "__main__":
	unittest.main()
