# Thai Braille Studio User Manual

Thai Braille Studio translates documents into braille, lays out the pages and sends them to a braille embosser.
It supports Thai, English, mathematics, music and several other languages.
You can use it in the main program, in Microsoft Word, in Notepad++ and with the NVDA screen reader.

Developed by the Thammikachon Foundation for the Blind in Thailand, under Royal Patronage. Free to use (GPL-3.0 license).

**How to read this manual:** each chapter is a heading. Screen reader users press **H** to move to the next heading,
or **1** and **2** to move by heading level. All shortcut keys are collected in the chapter "All shortcut keys" at the end.

## 1. Installing

**You need:** Windows 10 or 11, 64-bit, and administrator rights.

1. Download `ThaiBrailleStudio-X.Y.Z-x64.msi` from
   https://github.com/9Peera/ThaiBrailleStudio/releases/latest
2. Close all Microsoft Word and Notepad++ windows.
3. Open the downloaded file and press **Next** until **Install**.
4. If Windows asks whether to allow changes to your device, answer **Yes**.
5. When it is done, press **Finish**.

The installer sets up everything at once:

- The main program, with a shortcut in the Start menu
- The **Braille 1.0** tab in Microsoft Word (64-bit and 32-bit Office)
- A menu in Notepad++ (if Notepad++ was installed first)
- **Send to › อักษรเบรลล์ (Thai Braille Studio)** when you right-click a file
- The NVDA add-on: open the **Thai Braille Studio NVDA add-on** shortcut in the Start menu and NVDA asks whether to install it

**New versions:** install over the old version. There is no need to uninstall first, and your settings and corrections are kept.

**Uninstalling:** Windows Settings › Apps › Thai Braille Studio › Uninstall.

**Installing on many computers (classrooms):** administrators can install silently with
`msiexec /i ThaiBrailleStudio-X.Y.Z-x64.msi /qn`

## 2. Getting started

1. Open **Thai Braille Studio** from the Start menu.
2. Press **Ctrl+,** to open **Settings**.
3. In the **Interface language** group, choose ไทย (Thai) or English.
4. In the **Translation** group, choose the **Rule set** you use most.
   The default is Thai grade 2 (2016 standard) with English UEB grade 2.
5. In the **Braille embosser and paper** group, choose your embosser model, the paper and the Windows printer.
6. Press **Save**.

The settings are shared everywhere: the main program, Word, Notepad++ and NVDA. You only set them once.

## 3. Translating a document into braille

1. In the main program, press **Ctrl+O** (Open file).
2. Choose a document and press **Open**.
   The program opens Word (.docx), PDF, scanned images, EPUB, DAISY, HTML, text (.txt) and music files.
3. The program translates it at once and shows the braille pages.
   The status line tells you the number of pages and volumes.
4. If there is a **Check before embossing** list, read it first (see chapter 4).
5. Emboss (chapter 6) or save a file (chapter 7).

**Faster ways:**

- Drag a file onto the program window.
- Right-click a file › **Send to › อักษรเบรลล์ (Thai Braille Studio)**.
- Double-click a .brf, .pef, .musicxml, .mxl or .abc file.

**Changing the rule set or page size:** change it in Settings (Ctrl+,) and the open document is translated again at once.

## 4. Reading and checking the result

Each braille page is a read-only text box. Press Tab to move to the next page.
Use the arrow keys to read line by line and cell by cell, as on a braille display.

**Checking aids:**

| Key | What it does |
|---|---|
| F8 / Shift+F8 | Go to the next / previous point to check and read the reason |
| F9 | Show the print text under each braille line |
| Ctrl+D | Say the dots of the cell at the cursor |
| Enter | Go back to that word in the original |
| F4 | Change the paragraph format of this line |
| F2 | Correct the translation of this word (chapter 5) |

**Points to check** are places where the program made its own decision, such as a heading guessed from the word "Chapter",
list items, lines joined into a paragraph and words that had to be split. The **Check before embossing** list covers the
whole document, such as pictures without a description or pages read with OCR.

**Changing a paragraph format (F4):**

1. Put the cursor on a braille line and press **F4**.
2. Choose a format: paragraph, flush left, heading level 1–3, list item level 1–3, start a new paragraph,
   join with the paragraph above, or let the program decide.
3. Press **OK**. The document is laid out again; the original text is not changed.

**Viewing by sight (for teachers and parents):**

- Tick **Show as dots (simbraille)** to draw the braille dots on screen.
- Choose a **Screen size**: small, normal, large, extra large or huge.
- Tick **Show dot numbers** to see numbers such as 1245.

## 5. Correcting a wrong translation

When the program translates a word wrongly, you can teach it the right one. The program remembers it every time.

1. Put the cursor on the wrong word and press **F2**.
2. The **Word** box already holds the word, and the program says how it is translated now.
3. Choose what is wrong:
   - **The braille is wrong:** type the correct braille with **F D S J K L** pressed together (dots 1 to 6),
     like a braille writer, or type dot numbers such as `134-1-1345-1`.
   - **The word or the word break is wrong:** type the correct word, with `|` where words split, such as `ถูก|วาง`.
4. Choose whether it applies to **this document**, **all my documents** or **all documents, and send it to the team**.
5. Press **OK, translate again**.

**Seeing and managing all corrections:** press **Ctrl+Shift+K**.
You can remove corrections, export them to a file as a backup, or import them from a colleague.

**Team corrections (several people in one organization):**

1. Create a shared folder everyone can reach (network, OneDrive or Google Drive).
2. Everyone opens **Ctrl+Shift+K** and puts that folder in **Team shared folder**, with their own name.
3. The approver ticks **I am the approver** and sees the corrections waiting. Press **Approve** or **Reject**.
4. Approved corrections apply to everyone from the next translation.

## 6. Embossing braille

1. Check that the embosser is on and has paper.
2. Press **Ctrl+P**.
3. The program summarizes the pages, the paper and the settings to make on the embosser. Read it all.
4. Enter **Pages to emboss** if you do not want them all, for example
   `12-` (from page 12), `3, 7, 15-16` or `ก2` (the cover and contents pages).
5. Press **Emboss**.

**Paper jam or a spoiled page:** press Ctrl+P again and enter only the pages to emboss again.

**Dot size:** Settings › Braille embosser and paper › **Braille dot size**.
Choose standard (2.5 mm), small (2.2 mm) or Jumbo (3.2 mm).

## 7. Saving a braille file

1. Press **Ctrl+S**.
2. Choose the file type:
   - **BRF** for braille embossers and braille displays
   - **PEF**, the international standard format
   - **Unicode braille text**
3. Name the file and press **Save**.

A book split into volumes is also saved as one file per volume, such as `Title volume 1.brf`.

## 8. Printing simbraille on ordinary paper

Simbraille is braille printed as black circles on ordinary paper, for people who read it by sight.

1. Press **Ctrl+Shift+P**.
2. Choose the **Layout**: braille only, braille with print underneath, or braille with print beside it.
3. Choose the **Dot size**: actual size, 1.5, 2, 3 or 4 times.
4. Press **Print…** and choose an ordinary printer, or save as PDF.
   Or press **Save as HTML file…** to print it later.

For actual size, set the printer to 100% (no shrinking or enlarging).

## 9. Using Microsoft Word

Open Word and go to the **Braille 1.0** tab (press **Alt**, then **B1**).

**Translating the open document:**

1. Open the document in Word.
2. Press **Translate this document** (Alt, B1, T).
3. Word creates a new braille document, with pages as set in Settings.
4. Press **Emboss braille** (Alt, B1, E) or **Save BRF…** (Alt, B1, S).

**Buttons on the tab:**

| Button | Alt, B1, … | What it does |
|---|---|---|
| Translate this document | T | Translate into a new braille document |
| Open music… | M | Translate a MusicXML, ABC or Thai notation file |
| Emboss braille | E | Send to the braille embosser |
| Save BRF… | S | Save a BRF file |
| Edit braille… | D | Open the six-key braille editor |
| Back-translate braille file… | K | Open a BRF or PEF file and translate it back to print |
| Tactile graphic… | N | Make a tactile graphic from a picture |
| Next point / Previous point | X / V | Go to the points to check |
| Paragraph format | F | Format the paragraph at the cursor |
| Insert print page | P | Insert `[[หน้า n]]` where a page of the print book begins |
| Insert running head | H | Insert `[[หัวกระดาษ …]]` |
| Rule set, Cells per line, Lines per page | G, W, L | Translation settings on the tab |
| Settings… | O | Open all settings |
| Correct translation… | C | Correct the selected word |
| Report a problem… | R | Report a wrong translation |
| User manual | U | Open this manual |
| About | A | Program version |

**Word reads the document structure for you:** heading styles, numbered lists, tables, footnotes and the alternative text of pictures.
Use Word styles to structure your document and the braille comes out well organized with no changes.

**If the tab does not appear:** see "Troubleshooting".

## 10. Using Notepad++, Notepad and NVDA

**Notepad++:** the **Plugins › Thai Braille Studio** menu

1. Select text (or nothing, to translate the whole document).
2. Choose **Translate and show braille** or press **Ctrl+Alt+Shift+B**.
3. The result appears in the main program. Press **Enter** on any word to go back to it in Notepad++.

The menu also has Correct translation, Corrections, Settings, Report a problem and User manual.

**Notepad:** right-click a file › **Send to › อักษรเบรลล์ (Thai Braille Studio)**,
or NVDA users press **NVDA+Alt+B** in Notepad.

**NVDA:** install the add-on and use it in any program.

| Key | What it does |
|---|---|
| NVDA+Alt+B | Translate the selected text, or the whole document |
| NVDA+Alt+Shift+B | Translate the text on the clipboard |
| NVDA+Alt+O | Open a document or a braille file |
| NVDA+Alt+G | Change the rule set and say its name |
| NVDA+Alt+P | Insert a print page `[[หน้า n]]` |
| NVDA+Alt+Shift+H | Insert a running head |
| NVDA+Alt+K | Correct the translation of the selected word |
| NVDA+Alt+Shift+R | Report a problem |
| NVDA+Alt+H | Open the user manual |

Change the keys in NVDA › Preferences › Input gestures › Thai Braille Studio.

## 11. PDF, scanned documents and OCR

PDF files with text open at once. Scanned PDFs and pictures (.png .jpg .tif) must be read with OCR first.

1. Press **Ctrl+,** and go to the **OCR for scanned PDFs and pictures** group.
2. Choose the **Reader**:
   - **Typhoon OCR** is the most accurate for Thai. Enter an API key from opentyphoon.ai and press **Save API key**,
     then press **Test the connection**.
   - **Tesseract** works on your computer and sends nothing out. Install Tesseract with Thai first.
   - **Automatic** uses Typhoon when there is an API key, otherwise Tesseract.
3. Press **Save** and open the scanned file as usual (Ctrl+O).

**Always check OCR results before embossing.** Pages read with OCR are listed in "Check before embossing".

The API key is kept apart from the settings, encrypted with your Windows account, and never put in backups or problem reports.

## 12. Music

- **Staff notation:** open a MusicXML (.musicxml .xml .mxl) or ABC (.abc) file with Ctrl+O.
- **Thai notation:** open a text file written in Thai notation (ด ร ม ฟ ซ ล ท) and tick **This text file is Thai notation**.
- **In Word:** the **Open music…** button (Alt, B1, M).
- **In a text document:** put ABC music between ```` ```abc ```` and ```` ``` ````, or Thai notation between `<โน้ตไทย>` and `</โน้ตไทย>`.

## 13. Tactile graphics

1. Press **Ctrl+G** (in Word: the **Tactile graphic…** button).
2. Choose a picture file.
3. Choose the **Picture type** that matches it: line drawing, simple picture, map, chart, photo or detailed.
   The program chooses suitable settings, which you can adjust.
4. Look at the preview and adjust the darkness or line thickness until you are happy.
5. Add **braille labels** if you want: type the text, give the column and line, and press **Add label**,
   or click the preview where the label goes.
6. Then emboss, save a BRF, or copy the `[[ภาพนูน …]]` marker into a document.

**Pictures in Word documents:** Settings › Pictures in Word documents: choose **Use the picture description** or **Make tactile graphics**.
Or choose picture by picture: select a picture in Word and press **Tactile graphic…**.

## 14. The six-key braille editor

Use it to correct the translation cell by cell, or to type new braille.

1. Press **Ctrl+E** (in Word: the **Edit braille…** button).
2. Press **F D S J K L** together and release to type one cell, like a braille writer.
3. Press **F6** to hear the print text of the line, and **Ctrl+D** to hear the dots of the cell at the cursor.
4. Press **Ctrl+S** to save, **Ctrl+P** to emboss, or **Ctrl+E** to go back to the main view.

| Key | What it does |
|---|---|
| F D S J K L | Dots 1 2 3 4 5 6 |
| A and ; | Dots 7 and 8 |
| Space / Enter | Blank cell / new line |
| Ctrl+Enter | New page |

Untick **Six-key typing** to type ordinary letters.

## 15. Back-translating braille to print

1. Open a BRF or PEF file (Ctrl+O), or use the translation that is open.
2. Press **Ctrl+T**.
3. Read the result. Words that can be read as both Thai and English are listed at the end of the window; press **Space** to change one.
4. Save it as a text file or copy it.

Back-translation works for Thai and English only.

## 16. Translating a whole folder

Use it when you have many files, such as a term's worksheets.

1. Press **Ctrl+Shift+O**.
2. Choose the document folder (Alt+F). Tick **Include subfolders** (Alt+S) if you want.
3. Check the output folder (Alt+U). By default it is a "อักษรเบรลล์" (braille) folder next to the documents.
4. Press **Translate all** (Alt+T). The list shows the status of each file. Press **Stop** (Alt+X) at any time.
5. Select the files to emboss (Ctrl+A selects all) and press **Emboss selected** (Alt+P).

The program remembers which files were embossed. Open the same folder another day and press **Open the earlier list** (Alt+L) to continue.

## 17. Other languages

Choose the rule set for the language in Settings (or on the Word tab, in Notepad++, or with NVDA+Alt+G):

| Language | Rule set name in the list |
|---|---|
| Thai with English | Thai grade 2 (2016 standard) with English UEB grade 2 (the default), and the other sets starting with "Thai" |
| Thai only | Thai braille grade 2, Thai braille grade 1, Thai braille grade 0 |
| Whole document in mathematics | Nemeth mathematics |
| Lao | Lao |
| Vietnamese | Vietnamese uncontracted, grade 1 or grade 2 |
| Mandarin Chinese | Mandarin Chinese |
| Japanese | Japanese (kana) |
| Korean (including Old Hangul) | Korean |

Good to know: Japanese braille is written in kana, so kanji need a reading (furigana). Check Chinese readings with a braille reader.

## 18. Settings

Open with **Ctrl+,**. The settings are grouped:

| Group | What you set |
|---|---|
| Interface language | Language of the menus and windows: automatic (as Windows), ไทย (Thai) or English |
| Translation | Rule set, formatting (automatic, as the original, custom), paragraph indent |
| Braille embosser and paper | Model, paper, Windows printer, double-sided, copies, dot size |
| Text size and position | Cells per line, lines per page (0 = as the paper), left and top margins |
| Page numbers and running heads | Page number position, print page numbers, running head |
| Tables and footnotes | How tables are written, where footnotes go |
| Book | Cover page, contents, pages per volume, title, author, producer, braille translator and editor, braille proofreader, year |
| High-resolution tactile graphics | Graphics printer, dot spacing, dot height |
| Pictures in Word documents | Use the picture description, or make tactile graphics |
| OCR | Reader, API key, your school's own server |
| New versions | Check for a new version once a day |
| Backup and restore | Back up and restore the settings |

When you change the interface language, the main program changes at once. Word and Notepad++ change the next time you open them.
The NVDA add-on uses the same language as NVDA.

## 19. Backup and moving to another computer

1. Press **Ctrl+,** and go to the **Backup and restore** group.
2. Press **Back up…** (Alt+B) and save a `.tbsbackup` file.
3. On the new computer, double-click that file, or press **Restore…** (Alt+R).

The backup has all your settings and corrections, but no API key, and it does not change the printers of the new computer.

**Setting up every classroom computer the same way:** set up the first computer, save a backup in a shared folder,
then on each computer run
`thai-braille-studio.exe --restore "\\server\braille\classroom.tbsbackup"`

## 20. New versions

- The program checks for a new version once a day (you can turn this off in Settings › New versions).
- When there is a new version, a **New version…** button appears on the toolbar.
- Press it, then **Download and install**. The program checks the file before installing it.
- Save your work first, because the program closes to install.

## 21. Reporting problems and suggestions

1. Select the wrongly translated word (if any) and press **Ctrl+Shift+R** (in Word: the **Report a problem…** button).
2. Choose the subject: wrong translation, wrong back-translation, suggestion, or a problem using the program.
3. Type the word that was translated wrongly. The program shows how it is translated now.
4. Type the correct braille with F D S J K L.
5. Add details and how to contact you.
6. Press **Send by email**, **Send with Gmail**, **Send on GitHub** or **Copy the report**.

The report includes the program version and settings, but never an API key or a password.

## 22. All shortcut keys

**Main program:**

| Key | What it does |
|---|---|
| F1 | User manual |
| Ctrl+O | Open file |
| Ctrl+S | Save a braille file |
| Ctrl+P | Emboss braille |
| Ctrl+Shift+P | Print simbraille |
| Ctrl+, | Settings |
| Ctrl+G | Tactile graphics |
| Ctrl+E | Braille editor |
| Ctrl+T | Back-translate to print |
| Ctrl+Shift+O | Translate a whole folder |
| Ctrl+Shift+K | Corrections |
| Ctrl+Shift+R | Report a problem |
| F2 | Correct a translation |
| F4 | Paragraph format |
| F8 / Shift+F8 | Next / previous point to check |
| F9 | Print text under the braille |
| Ctrl+D | Dots of the cell at the cursor |
| Enter | Go back to the word in the original |

**Word:** press Alt, B1, then the letter in the table in chapter 9, or
Ctrl+Alt+Shift+N / B (next / previous point to check), Ctrl+Alt+Shift+P (print page), Ctrl+Alt+Shift+H (running head).

**Notepad++:** Ctrl+Alt+Shift+B (translate and show braille)

**NVDA:** see the table in chapter 10.

## 23. Troubleshooting

**The braille tab does not appear in Word**

1. Close every Word window and open Word again.
2. In Word go to File › Options › Add-ins, choose **COM Add-ins** in the Manage box and press **Go**.
3. Check that **Thai Braille Studio 1.0** is listed and ticked.
4. If it is not, choose **Disabled Items** in the Manage box, press **Go** and enable Thai Braille Studio.
5. If it still does not appear, install the latest version over the old one.

**Settings or Report a problem in Word does not open:** install version 1.0.2 or later.

**The embosser does not emboss**

1. Check the printer chosen in Settings › Windows printer (print queue).
2. Check the embosser model and paper.
3. Check the settings to make on the embosser, as the Emboss window says.

**A scanned PDF is read with many mistakes:** use Typhoon OCR instead of Tesseract, and always check the result before embossing.

**A word is translated wrongly:** teach the right one with F2 (chapter 5), then report it (chapter 21) so it is fixed in the next version.
