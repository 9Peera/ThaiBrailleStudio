# -*- coding: utf-8 -*-
# Thai Braille Studio for NVDA: translate the selection or the document in any program with Thai Braille Studio.
# The program translates (the same rules, settings and corrections as Word and Notepad++) and shows the braille;
# Enter on a braille word there puts the caret on the word back in Notepad, Notepad++ and other edit fields.
# Copyright (C) มูลนิธิธรรมิกชนเพื่อคนตาบอดในประเทศไทย ในพระบรมราชูปถัมภ์. GPL-3.0-or-later.

import os
import subprocess

import addonHandler
import api
import globalPluginHandler
import gui
import textInfos
import ui
import winUser
import wx
from scriptHandler import script

from . import logic

addonHandler.initTranslation()

CATEGORY = "Thai Braille Studio"
SCI_GETCODEPAGE = 2137
SCI_GETSELECTIONSTART = 2143
SCI_GETCURRENTPOS = 2008
EM_GETSEL = 0x00B0


def install_dir():
	"""Where the installer put the program (HKCU, then HKLM), else the usual folder."""
	import winreg
	for root in (winreg.HKEY_CURRENT_USER, winreg.HKEY_LOCAL_MACHINE):
		try:
			with winreg.OpenKey(root, r"Software\ThaiBrailleStudio") as k:
				d = winreg.QueryValueEx(k, "InstallDir")[0]
				if os.path.isfile(os.path.join(d, logic.EXE)):
					return d
		except OSError:
			pass
	d = os.path.join(os.environ.get("ProgramFiles", r"C:\Program Files"), "Thai Braille Studio")
	return d if os.path.isfile(os.path.join(d, logic.EXE)) else None


def run(args):
	d = install_dir()
	if not d:
		# Translators: spoken when Thai Braille Studio is not installed.
		ui.message(_("Thai Braille Studio is not installed. Install the program first."))
		return False
	try:
		subprocess.Popen([os.path.join(d, logic.EXE)] + list(args), close_fds=True)
		return True
	except OSError as e:
		# Translators: spoken when the program cannot be started; {error} is the reason.
		ui.message(_("Thai Braille Studio could not start: {error}").format(error=e))
		return False


def text_object(obj):
	"""Where to read text: the browse mode document on a web page, else the focus."""
	ti = getattr(obj, "treeInterceptor", None)
	if ti is not None and not getattr(ti, "passThrough", True):
		return ti
	return obj


def selection_start(obj, whole):
	"""Where the text sent starts, counted as the edit window counts (None when unknown)."""
	if whole:
		return 0
	hwnd = getattr(obj, "windowHandle", 0)
	cls = getattr(obj, "windowClassName", "")
	try:
		if cls == "Scintilla":
			return winUser.sendMessage(hwnd, SCI_GETSELECTIONSTART, 0, 0)
		start = getattr(obj.makeTextInfo(textInfos.POSITION_SELECTION), "_startOffset", None)
		return start
	except Exception:
		return None


class GlobalPlugin(globalPluginHandler.GlobalPlugin):
	scriptCategory = CATEGORY

	def send_text(self, text, obj=None, start=None):
		folder = os.path.join(os.environ.get("TEMP", os.path.expanduser("~")), "ThaiBrailleStudio")
		try:
			path = logic.temp_text(text, folder)
		except OSError as e:
			ui.message(str(e))
			return
		goto, name = None, ""
		if obj is not None:
			hwnd = getattr(obj, "windowHandle", 0)
			cls = getattr(obj, "windowClassName", "")
			codepage = None
			if cls == "Scintilla":
				try:
					codepage = winUser.sendMessage(hwnd, SCI_GETCODEPAGE, 0, 0)
				except Exception:
					pass
			goto = logic.goto_spec(cls, hwnd, codepage, start)
			try:
				name = logic.window_name(winUser.getWindowText(winUser.getForegroundWindow()))
			except Exception:
				name = ""
		if run(logic.studio_args(path, name, goto)):
			# Translators: spoken while the program opens with the braille.
			ui.message(_("Opening the braille in Thai Braille Studio"))

	@script(
		# Translators: input gesture description.
		description=_("Translates the selection, or the whole document, into braille in Thai Braille Studio"),
		gesture="kb:NVDA+alt+b",
	)
	def script_translate(self, gesture):
		obj = api.getFocusObject()
		src = text_object(obj)
		try:
			ti = src.makeTextInfo(textInfos.POSITION_SELECTION)
			whole = ti.isCollapsed
			if whole:
				ti = src.makeTextInfo(textInfos.POSITION_ALL)
			text = ti.text
		except (RuntimeError, NotImplementedError, LookupError, AttributeError):
			text, whole = "", True
		if not text.strip():
			# Translators: spoken when there is no text to translate.
			ui.message(_("No text to translate here"))
			return
		# the caret goes back only into the edit field itself, not a web page
		same = src is obj
		self.send_text(text, obj if same else None, selection_start(obj, whole) if same else None)

	@script(
		# Translators: input gesture description.
		description=_("Translates the text on the clipboard into braille in Thai Braille Studio"),
		gesture="kb:NVDA+alt+shift+b",
	)
	def script_translateClipboard(self, gesture):
		try:
			text = api.getClipData()
		except OSError:
			text = ""
		if not (text or "").strip():
			# Translators: spoken when the clipboard has no text.
			ui.message(_("There is no text on the clipboard"))
			return
		self.send_text(text)

	@script(
		# Translators: input gesture description.
		description=_("Opens a document (Word, PDF, scans, EPUB, DAISY, web page) or a braille file (BRF, PEF) in Thai Braille Studio"),
		gesture="kb:NVDA+alt+o",
	)
	def script_open(self, gesture):
		run(["--open"])

	@script(
		# Translators: input gesture description.
		description=_("Switches to the next common translation (Thai grade with English grade)"),
		gesture="kb:NVDA+alt+g",
	)
	def script_nextTranslation(self, gesture):
		path = logic.settings_path(os.environ.get("APPDATA", ""))
		rules = logic.next_rules(logic.read_settings(path).get("rules", ""))
		try:
			logic.set_rules(path, rules)
		except OSError as e:
			ui.message(str(e))
			return
		ui.message(logic.describe(rules, install_dir()))

	def before_caret(self):
		obj = api.getFocusObject()
		caret = obj.makeTextInfo(textInfos.POSITION_CARET)
		before = obj.makeTextInfo(textInfos.POSITION_ALL)
		before.setEndPoint(caret, "endToStart")
		return before.text

	def ask_and_type(self, prompt, title, suggested, make):
		def ask():
			gui.mainFrame.prePopup()
			try:
				d = wx.TextEntryDialog(gui.mainFrame, prompt, title, suggested)
				ok = d.ShowModal() == wx.ID_OK
				value = d.GetValue()
				d.Destroy()
			finally:
				gui.mainFrame.postPopup()
			if not ok:
				return
			marker = make(value)
			if not marker:
				return

			def send():
				import brailleInput
				brailleInput.handler.sendChars(marker)
				# Translators: spoken after a marker is typed, e.g. "Inserted [[หน้า 12]]".
				ui.message(_("Inserted {marker}").format(marker=marker))
			wx.CallLater(250, send)  # after the focus is back in the document
		wx.CallAfter(ask)

	@script(
		# Translators: input gesture description.
		description=_("Inserts a print page reference ([[หน้า n]]) at the cursor"),
		gesture="kb:NVDA+alt+p",
	)
	def script_insertPrintPage(self, gesture):
		try:
			before = self.before_caret()
		except (RuntimeError, NotImplementedError, LookupError, AttributeError):
			# Translators: spoken when the focus is not a text field.
			ui.message(_("Not in an editable text field"))
			return
		self.ask_and_type(
			# Translators: prompt of the print page reference dialog.
			_("Print page number that starts here:"),
			# Translators: title of the print page reference dialog.
			_("Print page reference"),
			logic.next_print_page(before),
			lambda v: logic.PRINT_PAGE_MARKER % logic.clean_page(v) if logic.clean_page(v) else "")

	@script(
		# Translators: input gesture description.
		description=_("Inserts a running head ([[หัวกระดาษ …]]) at the cursor, from the next braille page on"),
		gesture="kb:NVDA+alt+shift+h",
	)
	def script_insertRunningHead(self, gesture):
		try:
			before = self.before_caret()
		except (RuntimeError, NotImplementedError, LookupError, AttributeError):
			ui.message(_("Not in an editable text field"))
			return
		self.ask_and_type(
			# Translators: prompt of the running head dialog.
			_("Running head from the next braille page (empty = none):"),
			# Translators: title of the running head dialog.
			_("Running head"),
			logic.last_running_head(before),
			lambda v: logic.RUNNING_HEAD_MARKER % logic.clean_head(v) if logic.clean_head(v) else "[[หัวกระดาษ]]")

	def picked(self, most):
		try:
			return logic.picked(api.getFocusObject().makeTextInfo(textInfos.POSITION_SELECTION).text, most)
		except (RuntimeError, NotImplementedError, LookupError, AttributeError):
			return ""

	@script(
		# Translators: input gesture description.
		description=_("Corrects the translation of the selected word (six-key braille, dot numbers or the right word)"),
		gesture="kb:NVDA+alt+k",
	)
	def script_correct(self, gesture):
		run(["--correct", self.picked(60)])

	@script(
		# Translators: input gesture description.
		description=_("Reports a problem or a wrong translation, with the selected text"),
		gesture="kb:NVDA+alt+shift+r",
	)
	def script_report(self, gesture):
		run(["--report", self.picked(300)])

	@script(
		# Translators: input gesture description.
		description=_("Opens the settings of Thai Braille Studio"),
	)
	def script_settings(self, gesture):
		run(["--settings"])

	@script(
		# Translators: input gesture description.
		description=_("Opens the user manual of Thai Braille Studio"),
		gesture="kb:NVDA+alt+h",
	)
	def script_manual(self, gesture):
		run(["--manual"])
