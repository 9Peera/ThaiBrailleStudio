// Thai Braille Studio: the window. The translation, layout and printing run in the program (src/main.rs).
'use strict';

const { invoke } = window.__TAURI__.core;
const dialog = window.__TAURI__.dialog;
const $ = (id) => document.getElementById(id);

const state = { path: null, result: null, view: null, tactilePath: null, tactileRows: [] };
const KIND = { text: 'ข้อความ', music: 'โน้ตดนตรีสากล', 'thai-music': 'โน้ตไทย', braille: 'ไฟล์อักษรเบรลล์ ไม่ต้องแปล', document: 'เอกสาร' };

function say(text) { $('status').textContent = text; }

// ───────── pages ─────────

// the size of braille on screen (a light preference of this computer) and the view drawn as dots
const VIEW = { size: 1.5, sim: false };
try { const v = JSON.parse(localStorage.getItem('tbs-view') || '{}'); if (v.size) VIEW.size = Number(v.size); VIEW.sim = !!v.sim; } catch (_) { /* no storage */ }
function saveView() { try { localStorage.setItem('tbs-view', JSON.stringify(VIEW)); } catch (_) { /* no storage */ } }
function applyViewSize() { document.documentElement.style.setProperty('--braille-size', `${(0.9 * VIEW.size).toFixed(2)}rem`); }

async function drawSim(sec, i) {
  const r = state.result;
  const dual = $('dual').checked && r.print && r.print[i];
  try {
    const html = await invoke('simbraille', { pages: [r.pages[i]], labels: [r.labels[i] || ''], print: dual ? [r.print[i]] : null, title: r.name, layout: dual ? 'under' : 'braille', scale: VIEW.size, shadow: true });
    const div = document.createElement('div');
    div.className = 'sim-view';
    div.setAttribute('aria-hidden', 'true');
    div.innerHTML = html;
    sec.insertBefore(div, sec.querySelector('textarea'));
  } catch (e) { say(tx('วาดจุดไม่สำเร็จ: {0}', e)); }
}

function render() {
  const main = $('pages');
  main.replaceChildren();
  const r = state.result;
  const box = $('checks-box');
  if (!r) { box.hidden = true; return; }
  const pages = $('show-dots').checked ? r.dots : r.pages;
  pages.forEach((page, i) => {
    const sec = document.createElement('section');
    sec.className = 'page';
    const h = document.createElement('h2');
    h.id = `page-${i + 1}`;
    const label = r.labels[i] === '' ? tx('ปก') : r.labels[i];
    h.textContent = tx('หน้า {0} (ลำดับที่ {1} จาก {2})', label, i + 1, pages.length);
    sec.setAttribute('aria-labelledby', h.id);
    // a read-only text box: a screen reader reads it line by line, and the cursor tells F4 the paragraph
    const box = document.createElement('textarea');
    box.readOnly = true;
    box.className = $('show-dots').checked ? 'dots' : 'braille';
    const dual = $('dual').checked && r.print && r.print[i];
    box.value = dual ? page.map((l, k) => `${l}\n${r.print[i][k] || ''}`).join('\n') : page.join('\n');
    box.dataset.dual = dual ? '1' : '';
    if (dual) box.classList.add('dual');
    box.rows = Math.max(1, page.length * (dual ? 2 : 1));
    box.cols = Math.max(8, ...page.map((l) => [...l].length), ...(dual ? r.print[i].map((l) => [...l].length) : [])) + 1;
    box.spellcheck = false;
    box.dataset.page = i;
    box.setAttribute('aria-labelledby', h.id);
    sec.append(h, box);
    main.append(sec);
    if (VIEW.sim && !$('show-dots').checked) drawSim(sec, i);
  });
  const ul = $('checks');
  ul.replaceChildren(...r.checks.map((c) => { const li = document.createElement('li'); li.textContent = c; return li; }));
  box.hidden = r.checks.length === 0;
  $('review-help').hidden = !r.paragraphs || r.paragraphs.length === 0;
  $('area').textContent = r.area;
}

async function convert() {
  if (!state.path) return;
  say(tx('กำลังแปล…'));
  try {
    const r = await invoke('convert', { path: state.path, thaiMusic: $('thai-music').checked });
    state.result = r;
    render();
    document.title = `${r.name} — Thai Braille Studio`;
    for (const id of ['save', 'print']) $(id).disabled = false;
    const extra = [r.volumes > 1 ? tx('{0} เล่ม', r.volumes) : '', r.checks.length ? tx('ควรตรวจ {0} เรื่อง', r.checks.length) : '', r.review.length ? tx('จุดที่ควรตรวจ {0} จุด (F8)', r.review.length) : '', r.report ? tx('จัดรูปแบบ: {0}', r.report) : ''].filter(Boolean).join(' · ');
    say(tx('แปล {0} ({1}) แล้ว ได้ {2} หน้า', r.name, tx(KIND[r.kind]), r.pages.length) + (extra ? ' · ' + extra : ''));
  } catch (e) {
    state.result = null;
    render();
    for (const id of ['save', 'print']) $(id).disabled = true;
    say(tx('แปลไม่สำเร็จ: {0}', e));
  }
}

async function openFile() {
  const path = await dialog.open({
    multiple: false,
    directory: false,
    filters: [
      { name: tx('ไฟล์ที่แปลได้'), extensions: ['txt', 'md', 'docx', 'pdf', 'png', 'jpg', 'jpeg', 'tif', 'tiff', 'html', 'htm', 'xhtml', 'epub', 'opf', 'zip', 'musicxml', 'xml', 'mxl', 'abc', 'brf', 'pef'] },
      { name: tx('เอกสาร (Word, PDF, HTML, EPUB, DAISY)'), extensions: ['docx', 'pdf', 'html', 'htm', 'xhtml', 'epub', 'opf', 'zip'] },
      { name: tx('อักษรเบรลล์ (BRF, PEF)'), extensions: ['brf', 'pef', 'txt'] },
      { name: tx('โน้ตดนตรี'), extensions: ['musicxml', 'xml', 'mxl', 'abc'] },
      { name: tx('ข้อความ'), extensions: ['txt', 'md'] },
    ],
  });
  if (!path) return;
  state.path = path;
  await convert();
  $('pages').focus();
}

async function saveFile() {
  if (!state.result) return;
  const base = state.result.name.replace(/\.[^.]+$/, '');
  const path = await dialog.save({
    defaultPath: `${base}.brf`,
    filters: [
      { name: tx('อักษรเบรลล์สำหรับเครื่องพิมพ์ (BRF)'), extensions: ['brf'] },
      { name: 'Portable Embosser Format (PEF)', extensions: ['pef'] },
      { name: tx('ข้อความอักษรเบรลล์ (Unicode)'), extensions: ['txt'] },
    ],
  });
  if (!path) return;
  const format = path.toLowerCase().endsWith('.pef') ? 'pef' : path.toLowerCase().endsWith('.txt') ? 'txt' : 'brf';
  try {
    const r = state.result;
    const more = await invoke('save', { path, pages: r.pages, format, title: base, volumes: r.page_volumes || null, source: r.edited ? null : (r.source || null) });
    say(tx('บันทึก {0} แล้ว', path) + (more ? ' ' + more : ''));
  } catch (e) { say(tx('บันทึกไม่สำเร็จ: {0}', e)); }
}

// ───────── proofreading: F8 review points, F4 paragraph format, Ctrl+D dots ─────────

function pageBox(i) { return document.querySelector(`#pages textarea[data-page="${i}"]`); }

/// The page and line of the cursor (or of the last review point visited).
function caret() {
  const a = document.activeElement;
  if (a && a.tagName === 'TEXTAREA' && a.dataset.page !== undefined) {
    const raw = a.value.slice(0, a.selectionStart).split('\n').length - 1;
    const dual = a.dataset.dual === '1';
    return { page: Number(a.dataset.page), row: dual ? Math.floor(raw / 2) : raw, raw: dual ? raw - (raw % 2) : raw, box: a, col: a.selectionStart - a.value.lastIndexOf('\n', a.selectionStart - 1) - 1 };
  }
  return null;
}

function goTo(page, row) {
  const box = pageBox(page);
  if (!box) return;
  const lines = box.value.split('\n');
  const raw = box.dataset.dual === '1' ? row * 2 : row;
  const at = lines.slice(0, raw).reduce((n, l) => n + l.length + 1, 0);
  box.focus();
  box.setSelectionRange(at, at);
  box.scrollIntoView({ block: 'center' });
}

function review(step) {
  const r = state.result;
  if (!r || !r.review.length) { $('review-said').textContent = tx('ไม่มีจุดที่ควรตรวจ'); return; }
  const c = caret() || { page: -1, row: -1 };
  const key = (x) => x.page * 10000 + x.row;
  const here = key(c);
  let k = step > 0 ? r.review.findIndex((x) => key(x) > here) : r.review.map(key).findLastIndex((x) => x < here);
  let wrapped = '';
  if (k < 0) { k = step > 0 ? 0 : r.review.length - 1; wrapped = step > 0 ? tx('กลับไปจุดแรก ') : tx('ไปจุดสุดท้าย '); }
  const x = r.review[k];
  goTo(x.page, x.row);
  const label = r.labels[x.page] === '' ? tx('ปก') : r.labels[x.page];
  $('review-said').textContent = wrapped + tx('จุดที่ {0} จาก {1} หน้า {2} บรรทัด {3}: {4} — {5}', k + 1, r.review.length, label, x.row + 1, x.what, x.text);
}

async function openFormat() {
  const r = state.result;
  const c = caret();
  if (!r || !c || !r.paras || !state.path) { $('review-said').textContent = tx('วางเคอร์เซอร์ในหน้าอักษรเบรลล์ก่อน'); return; }
  const para = r.paras[c.page][c.row];
  if (para === undefined || para < 0) { $('review-said').textContent = tx('บรรทัดนี้ไม่ใช่ข้อความ (เลขหน้า หัวกระดาษ หรือบรรทัดว่าง)'); return; }
  const info = r.paragraphs[para];
  state.format = { info, page: c.page, row: c.row };
  if (!state.formats) state.formats = await invoke('formats');
  $('f-text').textContent = info.text;
  const now = state.formats.find((f) => f.word === info.format);
  $('f-now').textContent = tx('ตอนนี้เป็น {0}', now ? now.label : info.format);
  $('f-choices').replaceChildren(...state.formats.map((f) => {
    const l = document.createElement('label');
    const i = document.createElement('input');
    i.type = 'radio'; i.name = 'format'; i.value = f.word; i.checked = f.word === info.format;
    l.append(i, ' ', f.label);
    return l;
  }));
  $('format-dialog').showModal();
  ($('f-choices').querySelector('input:checked') || $('f-choices').querySelector('input')).focus();
}

async function applyFormat() {
  const pick = $('f-choices').querySelector('input:checked');
  if (!pick || !state.format) return;
  const { info, page, row } = state.format;
  try {
    await invoke('format_set', { path: state.path, key: info.key, format: pick.value });
    await convert();
    // back to the same paragraph
    const r = state.result;
    const idx = r.paragraphs.findIndex((p) => p.line === info.line);
    let spot = { page, row };
    r.paras.forEach((rows, pi) => { const k = rows.indexOf(idx); if (idx >= 0 && k >= 0 && spot.found === undefined) spot = { page: pi, row: k, found: true }; });
    goTo(spot.page, spot.row);
    $('review-said').textContent = tx('จัดเป็น {0} แล้ว', pick.parentElement.textContent.trim());
  } catch (e) { say(tx('แก้รูปแบบไม่สำเร็จ: {0}', e)); }
}

function sayDots() {
  const c = caret();
  if (!c) return;
  const line = c.box.value.split('\n')[c.raw] || '';
  const cell = [...line][c.col];
  if (!cell) { $('review-said').textContent = tx('ท้ายบรรทัด'); return; }
  const n = cell.codePointAt(0) - 0x2800;
  $('review-said').textContent = n < 0 || n > 255 ? cell : n === 0 ? tx('ช่องว่าง') : tx('จุด {0}', [1, 2, 3, 4, 5, 6, 7, 8].filter((d) => n & (1 << (d - 1))).join(' '));
}

function proofEvents() {
  document.addEventListener('keydown', (e) => {
    if (document.querySelector('dialog[open]') || !$('editor').hidden) return;
    if (e.key === 'F9' && !e.ctrlKey && !e.altKey) { e.preventDefault(); $('dual').checked = !$('dual').checked; dualChanged(); return; }
    if (e.key === 'F8' && !e.ctrlKey && !e.altKey) { e.preventDefault(); review(e.shiftKey ? -1 : 1); }
    else if (e.key === 'F4' && !e.ctrlKey && !e.altKey && !e.shiftKey) { e.preventDefault(); openFormat(); }
    else if (e.ctrlKey && !e.altKey && !e.shiftKey && e.code === 'KeyD') { e.preventDefault(); sayDots(); }
  });
  $('format-form').addEventListener('submit', (e) => { if (e.submitter && e.submitter.value === 'ok') applyFormat(); });
}

// ───────── print under the braille (F9), back-translation (Ctrl+T) ─────────

function dotsOfCells(line) { return [...line].map((c) => { const n = c.codePointAt(0) - 0x2800; return n < 0 || n > 255 ? c : n === 0 ? '0' : [1, 2, 3, 4, 5, 6, 7, 8].filter((d) => n & (1 << (d - 1))).join(''); }).join('-'); }

async function dualChanged() {
  const r = state.result;
  if (!r) return;
  if ($('dual').checked && !r.print) {
    say(tx('กำลังแปลกลับเป็นตัวพิมพ์… (ครั้งแรกใช้เวลาไม่กี่วินาที)'));
    try {
      const flat = await invoke('back_lines', { lines: r.pages.flat() });
      let k = 0;
      r.print = r.pages.map((p) => p.map(() => flat[k++]));
      say(tx('แสดงตัวพิมพ์ใต้บรรทัดอักษรเบรลล์แล้ว'));
    } catch (e) { say(tx('แปลกลับไม่สำเร็จ: {0}', e)); $('dual').checked = false; }
  }
  const c = caret();
  render();
  if (c) goTo(c.page, c.row);
}

async function showBack() {
  const pages = editorOpen() ? editorPages() : state.result && state.result.pages;
  if (!pages) { say(tx('เปิดไฟล์อักษรเบรลล์ (BRF, PEF) หรือแปลเอกสารก่อน')); return; }
  if (!$('back-dialog').open) $('back-dialog').showModal();
  $('back-status').textContent = tx('กำลังแปลกลับ…');
  try {
    const unchanged = !editorOpen() && state.result && !state.result.edited;
    const r = await invoke('back_pages', { pages, english: state.english || {}, path: unchanged ? state.path : null });
    $('back-text').value = r.text;
    const box = $('back-choices');
    box.replaceChildren(...r.choices.map((c) => {
      const l = document.createElement('label');
      const i = document.createElement('input');
      i.type = 'checkbox'; i.checked = c.chosen_english; i.dataset.cells = c.cells; i.dataset.english = c.english; i.dataset.thai = c.thai;
      i.addEventListener('change', () => { state.english = state.english || {}; state.english[c.cells] = i.checked; showBack(); });
      l.append(i, tx(' อ่านเป็นภาษาอังกฤษ "{0}" (ไม่เลือก = "{1}")', c.english, c.thai));
      return l;
    }));
    $('back-choices-box').hidden = r.choices.length === 0;
    $('back-status').textContent = [tx('แปลกลับแล้ว {0} ตัวอักษร', r.text.length), r.choices.length ? tx('คำที่อ่านได้ทั้งสองภาษา {0} คำ', r.choices.length) : '', r.unread ? tx('อ่านไม่ได้ {0} ช่อง', r.unread) : ''].filter(Boolean).join(' · ');
  } catch (e) { $('back-status').textContent = tx('แปลกลับไม่สำเร็จ: {0}', e); }
}

async function saveBack() {
  const base = (state.result ? state.result.name : tx('อักษรเบรลล์')).replace(/\.[^.]+$/, '');
  const path = await dialog.save({ defaultPath: tx('{0} (ตัวพิมพ์).txt', base), filters: [{ name: tx('ข้อความ'), extensions: ['txt'] }] });
  if (!path) return;
  try { await invoke('save_text', { path, text: $('back-text').value }); $('back-status').textContent = tx('บันทึก {0} แล้ว', path); }
  catch (e) { $('back-status').textContent = String(e); }
}

// ───────── six-key braille editor (Ctrl+E) ─────────

const PAGE_BREAK = '␌';
const ed = { keys: new Set(), chord: 0 };
function editorOpen() { return !$('editor').hidden; }
function editorPages() {
  return $('ed').value.split('\n' + PAGE_BREAK + '\n').map((p) => p.split('\n'));
}

function openEditor() {
  const r = state.result;
  $('ed').value = r ? r.pages.map((p) => p.join('\n')).join(`\n${PAGE_BREAK}\n`) : '';
  $('editor').hidden = false;
  $('pages').hidden = true;
  $('ed').focus();
  $('ed').setSelectionRange(0, 0);
  edPosition();
}

function closeEditor() {
  const pages = editorPages().map((p) => p.map((l) => l.replace(/\s+$/u, '')));
  const old = state.result || {};
  const a = state.view || {};
  state.result = {
    ...old, kind: old.kind || 'braille', name: old.name || tx('อักษรเบรลล์ใหม่'), pages, edited: true, page_volumes: pages.map(() => 1),
    dots: pages.map((p) => p.map(dotsOfCells)), labels: pages.map((_, i) => String(i + 1)), volumes: 1,
    paras: pages.map((p) => p.map(() => -1)), paragraphs: [], review: [], checks: old.checks || [], report: '', print: undefined,
    area: old.area || a.area || '', cells: old.cells || a.cells || 40, lines: old.lines || a.lines || 25,
  };
  $('editor').hidden = true;
  $('pages').hidden = false;
  for (const id of ['save', 'print']) $(id).disabled = false;
  render();
  say(tx('ใช้อักษรเบรลล์ที่แก้แล้ว {0} หน้า', pages.length));
}

function edLine() {
  const t = $('ed');
  const at = t.selectionStart;
  const before = t.value.slice(0, at);
  const lines = before.split('\n');
  const page = lines.filter((l) => l === PAGE_BREAK).length;
  const start = before.lastIndexOf('\n' + PAGE_BREAK + '\n');
  const inPage = (start < 0 ? before : before.slice(start + PAGE_BREAK.length + 2)).split('\n').length;
  const line = t.value.split('\n')[lines.length - 1] || '';
  return { page: page + 1, line: inPage, col: lines[lines.length - 1].length, text: line };
}

function edPosition() {
  const p = edLine();
  const cell = [...p.text][p.col];
  const width = (state.result && state.result.cells) || (state.view && state.view.cells) || 40;
  const len = [...p.text].length;
  const over = len > width ? tx(' · ยาวเกินกระดาษ {0} ช่อง', len - width) : '';
  $('ed-pos').textContent = p.text === PAGE_BREAK ? tx('หน้า {0}: ขึ้นหน้าใหม่', p.page) : tx('หน้า {0} บรรทัด {1} ช่อง {2}', p.page, p.line, p.col + 1) + (cell ? ' ' + tx('จุด {0}', dotsOfCells(cell)) : '') + tx(' · บรรทัดนี้ {0} ช่อง', len) + over;
}

function edInsert(text) {
  const t = $('ed');
  t.setRangeText(text, t.selectionStart, t.selectionEnd, 'end');
  edPosition();
}

function editorEvents() {
  const t = $('ed');
  t.addEventListener('keydown', async (e) => {
    if (e.ctrlKey && !e.altKey && e.key === 'Enter') { e.preventDefault(); edInsert(`\n${PAGE_BREAK}\n`); $('ed-said').textContent = tx('หน้าใหม่'); return; }
    if (e.key === 'F6') {
      e.preventDefault();
      const l = edLine().text;
      if (!l.trim() || l === PAGE_BREAK) { $('ed-said').textContent = tx('บรรทัดว่าง'); return; }
      try { $('ed-said').textContent = (await invoke('back_lines', { lines: [l] }))[0] || tx('อ่านไม่ได้'); } catch (err) { $('ed-said').textContent = String(err); }
      return;
    }
    if (e.ctrlKey && !e.altKey && !e.shiftKey && e.code === 'KeyD') {
      e.preventDefault();
      const p = edLine();
      const cell = [...p.text][p.col];
      $('ed-said').textContent = cell ? (cell === '\u2800' ? tx('ช่องว่าง') : tx('จุด {0}', dotsOfCells(cell).split('').join(' '))) : tx('ท้ายบรรทัด');
      return;
    }
    if (!$('ed-perkins').checked || e.ctrlKey || e.altKey || e.metaKey) return;
    if (DOT[e.code]) { e.preventDefault(); ed.keys.add(e.code); ed.chord |= 1 << (DOT[e.code] - 1); return; }
    if (e.code === 'Space') { e.preventDefault(); edInsert('\u2800'); return; }
    if (e.key.length === 1) e.preventDefault();
  });
  t.addEventListener('keyup', (e) => {
    if (DOT[e.code] && $('ed-perkins').checked) {
      e.preventDefault();
      ed.keys.delete(e.code);
      if (ed.keys.size === 0 && ed.chord) {
        const c = String.fromCodePoint(0x2800 + ed.chord);
        ed.chord = 0;
        edInsert(c);
        $('ed-said').textContent = tx('{0} จุด {1}', c, dotsOfCells(c).split('').join(' '));
      }
      return;
    }
    edPosition();
  });
  t.addEventListener('click', edPosition);
  t.addEventListener('blur', () => { ed.keys.clear(); ed.chord = 0; });
  $('ed-done').addEventListener('click', closeEditor);
  $('editor-open').addEventListener('click', () => (editorOpen() ? closeEditor() : openEditor()));
  $('back').addEventListener('click', showBack);
  $('back-save').addEventListener('click', saveBack);
  $('back-copy').addEventListener('click', async () => { try { await navigator.clipboard.writeText($('back-text').value); $('back-status').textContent = tx('คัดลอกแล้ว'); } catch (e) { $('back-status').textContent = String(e); } });
  $('dual').addEventListener('change', dualChanged);
  document.addEventListener('keydown', (e) => {
    if (document.querySelector('dialog[open]') || !e.ctrlKey || e.altKey || e.shiftKey) return;
    if (e.code === 'KeyE') { e.preventDefault(); editorOpen() ? closeEditor() : openEditor(); }
    else if (e.code === 'KeyT') { e.preventDefault(); showBack(); }
    else if (editorOpen() && e.code === 'KeyS') { e.preventDefault(); e.stopImmediatePropagation(); closeEditor(); saveFile(); }
    else if (editorOpen() && e.code === 'KeyP') { e.preventDefault(); e.stopImmediatePropagation(); closeEditor(); openPrint(); }
  }, true);
}

// ───────── simulated braille on an ordinary printer (Ctrl+Shift+P) ─────────

async function printLines(r) {
  if (!r.print) {
    const flat = await invoke('back_lines', { lines: r.pages.flat() });
    let k = 0;
    r.print = r.pages.map((p) => p.map(() => flat[k++]));
  }
  return r.print;
}

function simChoice() {
  return {
    layout: document.querySelector('input[name="sim-layout"]:checked').value,
    scale: Number($('sim-scale').value),
    shadow: $('sim-shadow').checked,
  };
}

async function inkPrint() {
  if (!state.result) { say(tx('แปลเอกสารหรือเปิดไฟล์อักษรเบรลล์ก่อน')); return; }
  const s = state.view && state.view.settings;
  if (s) {
    for (const r of document.querySelectorAll('input[name="sim-layout"]')) r.checked = r.value === (s.sim_layout || 'under');
    $('sim-scale').value = String(s.sim_scale || 1);
    if (!$('sim-scale').value) $('sim-scale').value = '1';
    $('sim-shadow').checked = s.sim_shadow !== false;
  }
  $('sim-status').textContent = '';
  $('sim-dialog').showModal();
}

async function simPages() {
  const r = state.result;
  const c = simChoice();
  // remembered for next time
  if (state.view) {
    const s = { ...state.view.settings, sim_layout: c.layout, sim_scale: c.scale, sim_shadow: c.shadow };
    try { state.view = await invoke('settings_set', { settings: s }); } catch (_) { /* keep going */ }
  }
  const print = c.layout === 'braille' ? null : await printLines(r);
  return invoke('simbraille', { pages: r.pages, labels: r.labels, print, title: r.name, layout: c.layout, scale: c.scale, shadow: c.shadow });
}

async function simPrint() {
  $('sim-status').textContent = tx('กำลังเตรียมหน้า…');
  try {
    $('ink-sheet').innerHTML = await simPages();
    $('sim-dialog').close();
    window.print();
    say(tx('เปิดหน้าต่างพิมพ์แล้ว เลือกเครื่องพิมพ์ปกติหรือบันทึกเป็น PDF'));
  } catch (e) { $('sim-status').textContent = tx('เตรียมพิมพ์ไม่สำเร็จ: {0}', e); }
}

async function simSave() {
  const r = state.result;
  $('sim-status').textContent = tx('กำลังเตรียมไฟล์…');
  try {
    const body = await simPages();
    const html = `<!DOCTYPE html>\n<html lang="${I18N.lang}"><head><meta charset="utf-8"><title>${r.name} — ${tx('ซิมเบรลล์')}</title><style>body{font-family:"Leelawadee UI","Noto Sans Thai",sans-serif;margin:12mm}.sim-page{margin:0 0 8mm}.sim-page h2{font-size:10pt;color:#555;margin:0 0 3mm}.sim-line{margin:0 0 1.2mm;break-inside:avoid}.sim-line svg{display:block;fill:#000;margin-bottom:1.5mm}.sim-print{font-size:11pt;line-height:1.25;white-space:pre-wrap;min-height:1em}.sim-row{display:flex;gap:6mm;align-items:center}.sim-cells{flex:0 0 auto}@media print{.sim-page{break-after:page;margin:0}}@page{margin:12mm}</style></head><body>${body}</body></html>\n`;
    const path = await dialog.save({ defaultPath: tx('{0} ซิมเบรลล์.html', r.name), filters: [{ name: 'HTML', extensions: ['html'] }] });
    if (!path) { $('sim-status').textContent = ''; return; }
    await invoke('save_text', { path, text: html });
    $('sim-status').textContent = tx('บันทึกแล้ว: {0}', path);
  } catch (e) { $('sim-status').textContent = tx('บันทึกไม่สำเร็จ: {0}', e); }
}

// ───────── a whole folder (Ctrl+Shift+O) ─────────

const batch = { items: [], output: '' };

function batchLine(i) {
  const name = i.file.split(/[\\/]/).pop();
  return [name, tx(i.status), i.pages ? tx('{0} หน้า', i.pages) : '', i.volumes > 1 ? tx('{0} เล่ม', i.volumes) : '', i.checks.length ? tx('ควรตรวจ {0}', i.checks.length) : '', i.printed ? tx('พิมพ์แล้ว {0}', i.printed) : ''].filter(Boolean).join(' · ');
}

function batchShow() {
  const sel = new Set([...$('batch-list').selectedOptions].map((o) => o.value));
  $('batch-list').replaceChildren(...batch.items.map((i) => { const o = new Option(batchLine(i), i.file); o.selected = sel.has(i.file); return o; }));
}

async function batchScan() {
  const folder = $('batch-folder').value.trim();
  if (!folder) { $('batch-status').textContent = tx('เลือกโฟลเดอร์เอกสารก่อน'); return; }
  try {
    const r = await invoke('batch_scan', { folder, subfolders: $('batch-sub').checked, output: $('batch-output').value.trim() || null });
    batch.items = r.items; batch.output = r.output;
    $('batch-output').value = r.output;
    batchShow();
    const left = r.items.filter((i) => i.status !== 'แปลแล้ว').length;
    $('batch-status').textContent = tx('พบ {0} ไฟล์ · ยังไม่ได้แปล {1} ไฟล์', r.items.length, left);
  } catch (e) { $('batch-status').textContent = String(e); }
}

async function batchRun() {
  if (!batch.items.length) await batchScan();
  if (!batch.items.length) return;
  const chosen = [...$('batch-list').selectedOptions].map((o) => o.value);
  const files = chosen.length ? chosen : batch.items.map((i) => i.file);
  $('batch-status').textContent = tx('กำลังแปล {0} ไฟล์…', files.length);
  try {
    await invoke('batch_run', { folder: $('batch-folder').value.trim(), output: batch.output, files });
    const bad = batch.items.filter((i) => files.includes(i.file) && i.status !== 'แปลแล้ว').length;
    $('batch-status').textContent = tx('แปลเสร็จ {0} ไฟล์', files.length) + (bad ? tx(' · ไม่สำเร็จ {0} ไฟล์', bad) : '') + tx(' · เก็บไว้ที่ {0}', batch.output);
  } catch (e) { $('batch-status').textContent = tx('หยุด: {0}', e); }
}

async function batchPrint() {
  const chosen = [...$('batch-list').selectedOptions].map((o) => o.value);
  const ready = batch.items.filter((i) => i.status === 'แปลแล้ว');
  const files = chosen.length ? chosen : ready.filter((i) => !i.printed).map((i) => i.file);
  if (!files.length) { $('batch-status').textContent = tx('ไม่มีไฟล์ที่แปลแล้วรอพิมพ์'); return; }
  const pages = $('batch-pages').value.trim();
  const total = batch.items.filter((i) => files.includes(i.file)).reduce((n, i) => n + i.pages, 0);
  if (!confirm(pages ? tx('พิมพ์ {0} ไฟล์ หน้า {1} ไปที่เครื่องพิมพ์อักษรเบรลล์?', files.length, pages) : tx('พิมพ์ {0} ไฟล์ ({1} หน้า) ไปที่เครื่องพิมพ์อักษรเบรลล์?', files.length, total))) return;
  $('batch-status').textContent = tx('กำลังส่งพิมพ์…');
  try { $('batch-status').textContent = await invoke('batch_print', { output: batch.output, files, selection: pages }); await batchScan(); }
  catch (e) { $('batch-status').textContent = tx('พิมพ์ไม่สำเร็จ: {0}', e); }
}

function batchEvents() {
  window.__TAURI__.event.listen('batch-progress', (e) => {
    const { index, total, item } = e.payload;
    const k = batch.items.findIndex((i) => i.file === item.file);
    if (k >= 0) batch.items[k] = item; else batch.items.push(item);
    batchShow();
    $('batch-status').textContent = `[${index + 1}/${total}] ${batchLine(item)}`;
  });
  $('batch').addEventListener('click', () => $('batch-dialog').showModal());
  $('batch-pick').addEventListener('click', async () => { const d = await dialog.open({ directory: true }); if (d) { $('batch-folder').value = d; $('batch-output').value = ''; batchScan(); } });
  $('batch-pick-out').addEventListener('click', async () => { const d = await dialog.open({ directory: true }); if (d) { $('batch-output').value = d; batchScan(); } });
  $('batch-sub').addEventListener('change', batchScan);
  $('batch-scan').addEventListener('click', batchScan);
  $('batch-run').addEventListener('click', batchRun);
  $('batch-stop').addEventListener('click', async () => { await invoke('batch_stop'); $('batch-status').textContent = tx('จะหยุดหลังไฟล์ที่กำลังแปล'); });
  $('batch-print').addEventListener('click', batchPrint);
  $('batch-open').addEventListener('click', async () => { try { await invoke('open_folder', { path: batch.output || $('batch-output').value }); } catch (e) { $('batch-status').textContent = String(e); } });
  $('batch-list').addEventListener('keydown', (e) => {
    if (e.ctrlKey && e.code === 'KeyA') { e.preventDefault(); [...$('batch-list').options].forEach((o) => { o.selected = true; }); }
  });
  $('ink').addEventListener('click', inkPrint);
  $('sim-print').addEventListener('click', simPrint);
  $('sim-save').addEventListener('click', simSave);
  $('view-size').value = String(VIEW.size);
  if (!$('view-size').value) $('view-size').value = '1.5';
  $('sim-view').checked = VIEW.sim;
  applyViewSize();
  $('view-size').addEventListener('change', () => { VIEW.size = Number($('view-size').value); saveView(); applyViewSize(); if (VIEW.sim) render(); });
  $('sim-view').addEventListener('change', () => { VIEW.sim = $('sim-view').checked; saveView(); render(); });
  document.addEventListener('keydown', (e) => {
    if (document.querySelector('dialog[open]') || !e.ctrlKey || !e.shiftKey || e.altKey) return;
    if (e.code === 'KeyP') { e.preventDefault(); e.stopImmediatePropagation(); inkPrint(); }
    else if (e.code === 'KeyO') { e.preventDefault(); e.stopImmediatePropagation(); $('batch-dialog').showModal(); }
  }, true);
}

// ───────── a new version ─────────

async function checkUpdate(manual) {
  let u = null;
  try { u = await invoke('update_check', { manual }); } catch (e) { if (manual) $('update-now-status').textContent = String(e); return; }
  if (!u) { if (manual) $('update-now-status').textContent = tx('ใช้รุ่นล่าสุดอยู่แล้ว'); return; }
  state.update = u;
  $('update').hidden = false;
  $('update').textContent = tx('มีรุ่นใหม่ {0}…', u.version);
  if (manual) { $('update-now-status').textContent = tx('มีรุ่นใหม่ {0}', u.version); openUpdate(); }
  else say(tx('มี Thai Braille Studio รุ่นใหม่ {0} ดูได้ที่ปุ่ม "มีรุ่นใหม่"', u.version));
}

function openUpdate() {
  const u = state.update;
  if (!u) return;
  $('update-what').textContent = tx('{0} (ตอนนี้ใช้รุ่น {1})', u.name || 'Thai Braille Studio ' + u.version, u.current) + `${u.size ? ` · ${u.size >= 1048576 ? (u.size / 1048576).toFixed(1) + ' MB' : Math.max(1, Math.round(u.size / 1024)) + ' KB'}` : ''}`;
  $('update-notes').value = u.notes || '';
  $('update-install').hidden = !u.installable;
  $('update-status').textContent = u.installable ? tx('ตัวติดตั้งตรวจสอบด้วย SHA-256 ก่อนติดตั้ง บันทึกงานก่อนกดติดตั้ง') : tx('เปิดหน้าดาวน์โหลดเพื่อติดตั้งรุ่นใหม่');
  if (!$('update-dialog').open) $('update-dialog').showModal();
  ($('update-install').hidden ? $('update-page') : $('update-install')).focus();
}

function updateEvents() {
  $('update').addEventListener('click', openUpdate);
  $('update-now').addEventListener('click', () => { $('update-now-status').textContent = tx('กำลังตรวจ…'); checkUpdate(true); });
  $('update-page').addEventListener('click', async () => {
    try { await invoke('open_release_page', { url: state.update.page }); } catch (_) { $('update-status').textContent = tx('เปิดเบราว์เซอร์ไม่ได้ ไปที่ {0}', state.update.page); }
  });
  $('update-skip').addEventListener('click', async () => { await invoke('update_skip', { version: state.update.version }); $('update').hidden = true; $('update-dialog').close(); say(tx('ข้ามรุ่น {0} แล้ว', state.update.version)); });
  $('update-install').addEventListener('click', async () => {
    $('update-install').disabled = true;
    try {
      const r = await invoke('update_install');
      $('update-status').textContent = r.message;
      if (r.quit) setTimeout(() => invoke('quit'), 2500); else $('update-install').disabled = false;
    } catch (e) { $('update-status').textContent = tx('ติดตั้งไม่สำเร็จ: {0}', e); $('update-install').disabled = false; }
  });
  window.__TAURI__.event.listen('update-progress', (e) => { $('update-status').textContent = e.payload; });
}

// ───────── correcting words (F2) and the corrections (Ctrl+Shift+K) ─────────

/// Six-key braille typing in an input: chords of F D S J K L (A ; for dots 7 8), Space a blank, Backspace.
function perkins(input, said, get, set) {
  const keys = new Set();
  let chord = 0;
  const tell = (t) => { said.textContent = t; };
  const dotsSay = (c) => { const n = c.codePointAt(0) - 0x2800; return n === 0 ? tx('ช่องว่าง') : tx('จุด {0}', [1, 2, 3, 4, 5, 6, 7, 8].filter((d) => n & (1 << (d - 1))).join(' ')); };
  input.addEventListener('keydown', (e) => {
    if (e.ctrlKey || e.altKey || e.metaKey) return;
    if (DOT[e.code]) { e.preventDefault(); keys.add(e.code); chord |= 1 << (DOT[e.code] - 1); return; }
    if (e.code === 'Space') { e.preventDefault(); set(get() + '\u2800'); tell(tx('ช่องว่าง')); return; }
    if (e.key === 'Backspace') { e.preventDefault(); const c = [...get()]; const gone = c.pop(); set(c.join('')); tell(gone ? tx('ลบ {0}', dotsSay(gone)) : tx('ว่าง')); return; }
    if (e.key.length === 1) e.preventDefault();
  });
  input.addEventListener('keyup', (e) => {
    if (!DOT[e.code]) return;
    e.preventDefault();
    keys.delete(e.code);
    if (keys.size === 0 && chord) { const c = String.fromCodePoint(0x2800 + chord); chord = 0; set(get() + c); tell(`${c} ${dotsSay(c)}`); }
  });
  input.addEventListener('blur', () => { keys.clear(); chord = 0; });
}

const fix = { cells: '' };

/// The braille word at the caret, and its print read back.
function chunkAt(line, col) {
  const cells = [...line];
  let a = col, b = col;
  while (a > 0 && cells[a - 1] && cells[a - 1] !== '\u2800') a--;
  while (b < cells.length && cells[b] !== '\u2800') b++;
  return { chunk: cells.slice(a, b).join(''), start: a };
}

async function wordAt(c) {
  let line = c.box.value.split('\n')[c.raw] || '';
  let col = c.col;
  const cellsLine = ((state.result && state.result.pages[c.page]) || [])[c.row];
  // shown as dot numbers ("1-0-12"): one number per cell
  if (cellsLine !== undefined && line !== cellsLine && !line.includes('\u2800')) { col = Math.min(line.slice(0, col).split('-').length - 1, [...cellsLine].length); line = cellsLine; }
  const { chunk, start } = chunkAt(line, col);
  let word = '';
  if (chunk.trim()) { try { word = (await invoke('back_lines', { lines: [chunk] }))[0]; } catch (_) { word = ''; } }
  return { chunk, start, word };
}

/// Enter on a page: the word in the print it came from (the caret put there in Notepad++, or its line told).
async function toSource() {
  const r = state.result;
  const c = caret();
  if (!r || !c || !state.path || !['text', 'document'].includes(r.kind)) return;
  const para = r.paras[c.page] ? r.paras[c.page][c.row] : -1;
  if (para === undefined || para < 0) { say(tx('บรรทัดนี้ไม่ใช่ข้อความ (เลขหน้า หัวกระดาษ หรือบรรทัดว่าง)')); return; }
  if (r.kind !== 'text') { say(tx('ย่อหน้า: {0}', r.paragraphs[para].text)); return; }
  const { chunk, start, word } = await wordAt(c);
  // which time this word is in the paragraph: the same braille word in its lines before the caret
  let nth = 0;
  r.paras.forEach((rows, pi) => rows.forEach((p, ri) => {
    if (p !== para || pi > c.page || (pi === c.page && ri > c.row)) return;
    const cells = r.pages[pi][ri].split('\u2800');
    let at = 0;
    for (const w of cells) { if (w === chunk && (pi < c.page || ri < c.row || at < start)) nth++; at += [...w].length + 1; }
  }));
  try { say(await invoke('source_place', { path: state.path, line: r.paragraphs[para].line, word: chunk ? word : '', nth })); } catch (e) { say(String(e)); }
}

async function fixShowNow() {
  const w = $('fix-word').value.trim();
  if (!w) { $('fix-now').textContent = ''; return; }
  try { const r = await invoke('word_braille', { text: w }); $('fix-now').textContent = tx('ตอนนี้แปลเป็น {0} ({1})', r.cells, r.dots); } catch (e) { $('fix-now').textContent = String(e); }
}

function fixSetCells(c, fromDots) {
  fix.cells = c;
  $('fix-perkins').value = c;
  if (!fromDots) $('fix-dots').value = dotsOfCells(c);
}

async function openFix(word) {
  let w = word;
  if (w === undefined) { const c = caret(); w = c ? (await wordAt(c)).word : ''; }
  $('fix-word').value = w || '';
  fixSetCells('');
  $('fix-right').value = '';
  $('fix-status').textContent = '';
  $('fix-scope').options[0].disabled = !state.path || (state.origin && state.origin.temp);
  $('fix-dialog').showModal();
  fixShowNow();
  $('fix-word').focus();
  $('fix-word').select();
}

async function fixSave() {
  const kind = document.querySelector('input[name="fix-kind"]:checked').value;
  const result = kind === 'braille' ? fix.cells : $('fix-right').value;
  try {
    const msg = await invoke('correction_save', { path: state.path || null, kind, source: $('fix-word').value, result, scope: $('fix-scope').value });
    const c = caret();
    if (state.path) await convert();
    if (c) goTo(c.page, c.row);
    say(msg);
  } catch (e) { say(tx('จำคำแก้ไม่ได้: {0}', e)); }
}

const words = { view: null };
const ruleLine = (r) => `${r.source} → ${r.kind === 'braille' ? `${r.result} (${dotsOfCells(r.result)})` : r.result}${r.kind === 'text' ? tx(' (คำ)') : r.kind === 'back' ? tx(' (แปลกลับ)') : ''}${r.by ? ` · ${r.by}` : ''}`;

async function wordsLoad() {
  const v = await invoke('corrections_view');
  words.view = v;
  $('words-mine').replaceChildren(...v.user.map((r, i) => new Option(ruleLine(r), i)));
  $('team-list').replaceChildren(...v.team.map((r, i) => new Option(ruleLine(r), i)));
  $('team-pending').replaceChildren(...v.pending.map((p, i) => new Option(`${p.who} · ${ruleLine(p.rule)}${p.team ? tx(' · ของทีมตอนนี้ {0}', p.team) : tx(' · คำใหม่')}`, i)));
  $('team-folder').value = v.team_folder; $('team-name').value = v.user_name; $('team-approver').checked = v.approver;
  $('team-approve').hidden = !v.approver;
  $('words-status').textContent = tx('คำแก้ของฉัน {0} คำ', v.user.length) + (v.team_folder ? (v.team_reachable ? tx(' · ของทีม {0} คำ', v.team.length) + (v.approver ? tx(' · รออนุมัติ {0}', v.pending.length) : '') : tx(' · เข้าโฟลเดอร์ของทีมไม่ได้ตอนนี้ (การแปลยังทำงานตามปกติ)')) : '');
}

function wordsEvents() {
  const run = async (f) => { try { const m = await f(); if (m) $('words-status').textContent = m; await wordsLoad(); } catch (e) { $('words-status').textContent = String(e); } };
  const chosen = (id) => [...$(id).selectedOptions].map((o) => Number(o.value));
  $('words').addEventListener('click', async () => { $('words-dialog').showModal(); await wordsLoad(); $('words-mine').focus(); });
  $('words-del').addEventListener('click', () => run(async () => { for (const i of chosen('words-mine')) { const r = words.view.user[i]; await invoke('correction_remove', { kind: r.kind, source: r.source, team: false }); } return tx('เอาออกแล้ว'); }));
  $('words-mine').addEventListener('keydown', (e) => { if (e.key === 'Delete') { e.preventDefault(); $('words-del').click(); } });
  $('words-export').addEventListener('click', () => run(async () => { const p = await dialog.save({ defaultPath: tx('คำแก้.json'), filters: [{ name: tx('คำแก้'), extensions: ['json'] }] }); return p ? invoke('corrections_export', { path: p }) : ''; }));
  $('words-import').addEventListener('click', () => run(async () => { const p = await dialog.open({ filters: [{ name: tx('คำแก้'), extensions: ['json'] }] }); return p ? invoke('corrections_import', { path: p }) : ''; }));
  $('team-pick').addEventListener('click', async () => { const d = await dialog.open({ directory: true }); if (d) $('team-folder').value = d; });
  $('team-save').addEventListener('click', () => run(async () => { await invoke('corrections_team', { folder: $('team-folder').value, name: $('team-name').value, approver: $('team-approver').checked }); return tx('บันทึกการตั้งค่าทีมแล้ว'); }));
  $('team-approver').addEventListener('change', () => $('team-save').click());
  $('team-propose').addEventListener('click', () => run(() => invoke('corrections_propose_all')));
  const decide = (approve) => run(() => invoke('corrections_decide', { items: chosen('team-pending').map((i) => [words.view.pending[i].file, words.view.pending[i].rule]), approve }));
  $('team-yes').addEventListener('click', () => decide(true));
  $('team-no').addEventListener('click', () => decide(false));
  $('team-del').addEventListener('click', () => run(async () => { for (const i of chosen('team-list')) { const r = words.view.team[i]; await invoke('correction_remove', { kind: r.kind, source: r.source, team: true }); } return tx('เอาออกจากทีมแล้ว'); }));
  // F2
  perkins($('fix-perkins'), $('fix-said'), () => fix.cells, (c) => fixSetCells(c));
  $('fix-dots').addEventListener('input', async () => { try { fixSetCells((await invoke('report_dots', { dots: $('fix-dots').value })).cells, true); $('fix-said').textContent = ''; } catch (e) { $('fix-said').textContent = String(e); } });
  $('fix-word').addEventListener('input', fixShowNow);
  for (const r of document.querySelectorAll('input[name="fix-kind"]')) r.addEventListener('change', () => { const b = r.value === 'braille' && r.checked; if (r.checked) { $('fix-braille').hidden = !b; $('fix-text').hidden = b; } });
  $('fix-form').addEventListener('submit', (e) => { if (e.submitter && e.submitter.value === 'ok') fixSave(); });
  // remembering choices made while reading back
  $('back-remember').addEventListener('click', async () => {
    const boxes = [...$('back-choices').querySelectorAll('input[type=checkbox]')];
    if (!boxes.length) { $('back-status').textContent = tx('ไม่มีคำให้จำ'); return; }
    try {
      for (const b of boxes) {
        const text = b.checked ? b.dataset.english : b.dataset.thai;
        if (text !== undefined) await invoke('correction_save', { path: null, kind: 'back', source: b.dataset.cells, result: text, scope: 'user' });
      }
      $('back-status').textContent = tx('จำการเลือก {0} คำแล้ว ใช้กับการแปลกลับครั้งต่อไป', boxes.length);
    } catch (e) { $('back-status').textContent = String(e); }
  });
  document.addEventListener('keydown', (e) => {
    if (document.querySelector('dialog[open]') || !$('editor').hidden) return;
    if (e.key === 'F2' && !e.ctrlKey && !e.altKey && !e.shiftKey) { e.preventDefault(); openFix(); }
    else if (e.key === 'Enter' && !e.ctrlKey && !e.altKey && !e.shiftKey && caret()) { e.preventDefault(); toSource(); }
    else if (e.ctrlKey && e.shiftKey && !e.altKey && e.code === 'KeyK') { e.preventDefault(); $('words').click(); }
  });
}

// ───────── settings ─────────

function fieldsOf(form) { return [...form.elements].filter((e) => e.name); }

function getPath(obj, path) { return path.split('.').reduce((o, k) => (o == null ? o : o[k]), obj); }
function setPath(obj, path, v) {
  const ks = path.split('.');
  const last = ks.pop();
  const o = ks.reduce((x, k) => x[k], obj);
  o[last] = v;
}

function fillPapers(form, view) {
  const e = view.embossers.find((x) => x.id === form.embosser.value) || view.embossers[0];
  form.paper.replaceChildren(...e.papers.map((p) => new Option(p.label, p.id)));
  if (e.papers.some((p) => p.id === view.settings.paper)) form.paper.value = view.settings.paper;
  form.duplex.disabled = !e.duplex;
}

async function fillPrinters(form, view) {
  let list = [];
  try { list = await invoke('printers'); } catch (_) { list = []; }
  for (const name of ['printer', 'graphics_printer']) {
    const sel = form[name];
    const current = view.settings[name];
    const opts = [new Option(tx('(ยังไม่ได้เลือก)'), '')].concat(list.map((p) => new Option(p, p)));
    if (current && !list.includes(current)) opts.push(new Option(tx('{0} (ไม่พบในเครื่องนี้)', current), current));
    sel.replaceChildren(...opts);
    sel.value = current || '';
  }
}

function showView(view) {
  state.view = view;
  const form = $('settings-form');
  form.rules.replaceChildren(...view.rules.map((c) => new Option(c.label, c.name)));
  const groups = new Map();
  for (const e of view.embossers) {
    const key = e.maker || tx('ไฟล์');
    if (!groups.has(key)) groups.set(key, []);
    groups.get(key).push(e);
  }
  form.embosser.replaceChildren(...[...groups].map(([maker, list]) => {
    const g = document.createElement('optgroup');
    g.label = maker;
    g.append(...list.map((e) => new Option(e.name, e.id)));
    return g;
  }));
  for (const el of fieldsOf(form)) {
    if (el.name === 'paper' || el.name === 'printer' || el.name === 'graphics_printer') continue;
    const v = getPath(view.settings, el.name);
    if (el.type === 'checkbox') el.checked = !!v; else el.value = v ?? '';
  }
  fillPapers(form, view);
  $('auto-rules').disabled = form.formatting.value !== 'custom';
  $('ocr-key').value = '';
  invoke('ocr_status').then((t) => { $('ocr-status').textContent = t; });
  $('settings-area').textContent = view.area;
  $('area').textContent = view.area;
}

function readForm() {
  const form = $('settings-form');
  const s = structuredClone(state.view.settings);
  for (const el of fieldsOf(form)) {
    const old = getPath(s, el.name);
    let v = el.type === 'checkbox' ? el.checked : el.value;
    if (typeof old === 'number') v = Number(v) || 0;
    setPath(s, el.name, v);
  }
  return s;
}

async function openSettings() {
  const view = state.view || await invoke('settings_get');
  showView(view);
  await fillPrinters($('settings-form'), view);
  $('settings-dialog').showModal();
}

async function saveSettings() {
  try {
    const view = await invoke('settings_set', { settings: readForm() });
    if (languageOf(view.settings.ui_language) !== I18N.lang) {
      // the page is laid out in one language: open it again in the other
      await invoke('ui_language_set', { lang: languageOf(view.settings.ui_language) });
      location.reload();
      return;
    }
    showView(view);
    say(tx('บันทึกการตั้งค่าแล้ว · {0}', view.area));
    await convert();
  } catch (e) { say(tx('บันทึกการตั้งค่าไม่สำเร็จ: {0}', e)); }
}

/// The settings as the form has them, saved without leaving the dialog (before testing OCR).
async function saveSettingsQuietly() { showView(await invoke('settings_set', { settings: readForm() })); }

// ───────── print ─────────

async function planPrint() {
  if (!state.result) return;
  try {
    const plan = await invoke('print_plan', { labels: state.result.labels, selection: $('print-pages').value });
    $('print-summary').textContent = plan.summary;
    $('print-panel').textContent = plan.panel;
    $('print-count').textContent = tx('จะพิมพ์ {0} หน้า', plan.pages) + (state.result.checks.length ? tx(' · ยังมีเรื่องที่ควรตรวจ {0} เรื่อง', state.result.checks.length) : '');
    $('print-go').disabled = plan.pages === 0 || !plan.ready;
  } catch (e) {
    $('print-count').textContent = String(e);
    $('print-go').disabled = true;
  }
}

async function openPrint() {
  if (!state.result) return;
  await planPrint();
  $('print-dialog').showModal();
  $('print-pages').select();
}

async function doPrint() {
  say(tx('กำลังส่งพิมพ์…'));
  try {
    const msg = await invoke('print', { pages: state.result.pages, labels: state.result.labels, selection: $('print-pages').value, title: state.result.name });
    say(msg);
  } catch (e) { say(tx('พิมพ์ไม่สำเร็จ: {0}', e)); }
}

// ───────── tactile graphics ─────────

// the settings each kind of picture gives (tbs::tactile::Preset): mode, fill, thicken, specks
const PRESETS = { 'ลายเส้น': ['อัตโนมัติ', 'ทึบ', 0, 3], 'ไม่ซับซ้อน': ['พื้นที่', 'ห่าง', 0, 6], 'แผนที่': ['อัตโนมัติ', 'ทึบ', 1, 2], 'แผนภูมิ': ['พื้นที่', 'ทแยง', 0, 3], 'ภาพถ่าย': ['เส้น', 'ทึบ', 0, 8], 'ละเอียด': ['อัตโนมัติ', 'ทึบ', 0, 1] };
const tlabels = [];

function tactileOptions() {
  const w = [];
  if ($('t-kind').value) w.push(`ชนิด=${$('t-kind').value}`);
  w.push(`แบบ=${$('t-mode').value}`);
  if ($('t-mode').value === 'พื้นที่') w.push(`ลาย=${$('t-fill').value}`);
  if ($('t-threshold').value) w.push(`เข้ม=${$('t-threshold').value}`);
  w.push(`หนา=${Number($('t-thicken').value) || 0}`);
  if ($('t-invert').checked) w.push('กลับสี');
  if ($('t-speck').value !== '') w.push(`ลบจุด=${$('t-speck').value}`);
  if ($('t-cappos').value === 'ล่าง') w.push('คำอธิบาย=ล่าง');
  for (const l of tlabels) w.push(`ป้าย=${l.col},${l.row}:"${l.text.replace(/"/g, "'")}"`);
  return w.join(' ');
}

function showLabels() {
  $('t-labels').replaceChildren(...tlabels.map((l, i) => new Option(tx('{0} — คอลัมน์ {1} บรรทัด {2}', l.text, l.col, l.row), i)));
}

function tactileEvents() {
  $('t-kind').addEventListener('change', () => {
    const p = PRESETS[$('t-kind').value];
    if (p) { $('t-mode').value = p[0]; $('t-fill').value = p[1]; $('t-thicken').value = p[2]; $('t-speck').value = p[3]; }
    if (state.tactilePath) previewPicture();
  });
  for (const id of ['t-mode', 't-fill', 't-cappos']) $(id).addEventListener('change', () => { if (state.tactilePath) previewPicture(); });
  $('t-label-add').addEventListener('click', () => {
    const text = $('t-label-text').value.trim();
    if (!text) { $('t-result').textContent = tx('พิมพ์ข้อความป้ายก่อน'); $('t-label-text').focus(); return; }
    tlabels.push({ text, col: Math.max(1, Number($('t-label-col').value) || 1), row: Math.max(1, Number($('t-label-row').value) || 1) });
    showLabels();
    $('t-label-text').value = '';
    $('t-result').textContent = tx('เพิ่มป้าย "{0}" แล้ว', text);
    if (state.tactilePath) previewPicture();
  });
  $('t-label-text').addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); $('t-label-add').click(); } });
  $('t-label-del').addEventListener('click', () => {
    const gone = [...$('t-labels').selectedOptions].map((o) => Number(o.value)).sort((a, b) => b - a);
    for (const i of gone) tlabels.splice(i, 1);
    showLabels();
    if (state.tactilePath) previewPicture();
  });
  $('t-labels').addEventListener('keydown', (e) => { if (e.key === 'Delete') { e.preventDefault(); $('t-label-del').click(); } });
  // a click on the preview: the cell and line there (each cell 2 × 3 dots of 6 pixels)
  $('t-image').addEventListener('click', (e) => {
    const img = $('t-image');
    const ratio = img.naturalWidth / img.clientWidth;
    const r = img.getBoundingClientRect();
    $('t-label-col').value = Math.floor(((e.clientX - r.left) * ratio) / 12) + 1;
    $('t-label-row').value = Math.floor(((e.clientY - r.top) * ratio) / 18) + 1;
    $('t-result').textContent = tx('ตำแหน่งป้าย: คอลัมน์ {0} บรรทัด {1}', $('t-label-col').value, $('t-label-row').value);
    $('t-label-text').focus();
  });
  const choose = async (tactile) => {
    try {
      const msg = await invoke('picture_choose', { key: state.pictureKey, tactile, options: tactileOptions() });
      // a document open here is translated again with the choice
      if (state.docPictures && state.docPictures.some((p) => p.key === state.pictureKey)) { await convert(); await loadDocPictures(); $('t-result').textContent = msg.replace(tx(' แปลเอกสาร Word ใหม่เพื่อดูผล'), tx(' แปลเอกสารใหม่แล้ว')); }
      else $('t-result').textContent = msg;
    } catch (e) { $('t-result').textContent = tx('ไม่สำเร็จ: {0}', e); }
  };
  $('t-docpics').addEventListener('change', async () => {
    const p = state.docPictures[Number($('t-docpics').value)];
    if (!p) return;
    if (!p.readable) { $('t-result').textContent = tx('ภาพนี้เป็นแบบที่ทำภาพนูนไม่ได้ (เช่น EMF/WMF หรือ SVG) บันทึกเป็น PNG หรือ JPEG แทน'); return; }
    $('t-caption').value = p.description;
    await openTactileFor({ path: p.path, key: p.key, label: tx('ภาพจากเอกสาร: {0}', p.description || tx('ไม่มีคำอธิบาย')), options: p.options });
  });
  $('t-word-use').addEventListener('click', () => choose(true));
  $('t-word-describe').addEventListener('click', () => choose(false));
  $('t-word-reset').addEventListener('click', () => choose(null));
}

/// The tactile dialog with a picture from Word (its key: the choice is kept for that picture).
async function openTactileFor(t) {
  state.tactilePath = t.path;
  state.pictureKey = t.key || null;
  $('t-file').textContent = t.key ? (t.label || tx('ภาพจากเอกสาร Word')) : t.path;
  $('t-hires').disabled = false;
  for (const id of ['t-word-use', 't-word-describe', 't-word-reset']) $(id).hidden = !t.key;
  $('t-word').hidden = !t.key;
  $('t-word').textContent = tx('ปรับตัวเลือกจนพอใจ แล้วกด "ใช้เป็นภาพนูนในเอกสาร" โปรแกรมจำภาพนี้ไว้ ใช้ทุกครั้งที่แปลเอกสารที่มีภาพนี้');
  if (t.options) applyTactileOptions(t.options);
  if (!$('tactile-dialog').open) $('tactile-dialog').showModal();
  await previewPicture();
}

/// The dialog's fields from a kept choice's options ("ชนิด=… ป้าย=…").
function applyTactileOptions(o) {
  const get = (k) => { const m = o.match(new RegExp(`(?:^|\\s)${k}=(\\S+)`)); return m ? m[1] : null; };
  $('t-kind').value = get('ชนิด') || '';
  const p = PRESETS[$('t-kind').value];
  $('t-mode').value = get('แบบ') || (p ? p[0] : 'อัตโนมัติ');
  $('t-fill').value = get('ลาย') || (p ? p[1] : 'ทึบ');
  $('t-thicken').value = get('หนา') || (p ? p[2] : 0);
  $('t-speck').value = get('ลบจุด') || (p ? p[3] : 2);
  $('t-threshold').value = get('เข้ม') || '';
  $('t-invert').checked = /(^|\s)กลับสี(\s|$)/.test(o);
  $('t-cappos').value = get('คำอธิบาย') === 'ล่าง' ? 'ล่าง' : 'บน';
  tlabels.length = 0;
  for (const m of o.matchAll(/ป้าย=(\d+),(\d+):"([^"]*)"/g)) tlabels.push({ col: Number(m[1]), row: Number(m[2]), text: m[3] });
  showLabels();
}

/// The pictures of the open document, to choose one by one.
async function loadDocPictures() {
  state.docPictures = [];
  $('t-docpics-box').hidden = true;
  if (!state.path || (state.origin && state.origin.temp)) return;
  try { state.docPictures = await invoke('document_pictures', { path: state.path }); } catch (_) { return; }
  if (!state.docPictures.length) return;
  const mark = (c) => (c === true ? tx(' — ภาพนูน') : c === false ? tx(' — คำอธิบาย') : '');
  $('t-docpics').replaceChildren(new Option('—', ''), ...state.docPictures.map((p, i) => new Option(tx('ภาพ {0}: {1}', i + 1, p.description || tx('ไม่มีคำอธิบาย')) + (p.readable ? '' : tx(' (ทำภาพนูนไม่ได้)')) + mark(p.chosen), i)));
  $('t-docpics-box').hidden = false;
}

async function openTactile() {
  $('tactile-dialog').showModal();
  await loadDocPictures();
}

async function pickPicture() {
  const path = await dialog.open({ multiple: false, filters: [{ name: tx('ภาพ'), extensions: ['png', 'jpg', 'jpeg', 'bmp', 'gif', 'tif', 'tiff', 'webp'] }] });
  if (!path) return;
  state.tactilePath = path;
  $('t-file').textContent = path;
  $('t-hires').disabled = false;
  await previewPicture();
}

async function previewPicture() {
  if (!state.tactilePath) { $('t-result').textContent = tx('เลือกภาพก่อน'); return; }
  try {
    const v = await invoke('tactile_preview', {
      path: state.tactilePath, options: tactileOptions(), cells: Number($('t-cells').value) || 30,
      lines: Number($('t-lines').value) || 20, caption: $('t-caption').value,
    });
    state.tactileRows = v.rows;
    $('t-image').src = v.preview;
    $('t-image').hidden = false;
    $('t-cells-view').textContent = v.rows.join('\n');
    $('t-marker').value = v.marker;
    $('t-result').textContent = tx('ผลภาพนูน: {0} · {1} บรรทัด', v.description, v.rows.length);
    for (const id of ['t-copy', 't-brf', 't-print']) $(id).disabled = v.rows.length === 0;
  } catch (e) { $('t-result').textContent = tx('ทำภาพนูนไม่สำเร็จ: {0}', e); }
}

async function tactileOut(to) {
  try {
    $('t-result').textContent = await invoke('tactile_output', { rows: state.tactileRows, caption: $('t-caption').value, below: $('t-cappos').value === 'ล่าง', to });
  } catch (e) { $('t-result').textContent = tx('ไม่สำเร็จ: {0}', e); }
}

// ───────── start ─────────

// ───────── language and user manual ─────────

/// "th" or "en" for the setting ("auto" follows the language of Windows, which the window shares).
function languageOf(setting) {
  if (setting === 'th' || setting === 'en') return setting;
  return (navigator.language || '').toLowerCase().startsWith('th') ? 'th' : 'en';
}

async function applyLanguage(setting) {
  const lang = languageOf(setting);
  await invoke('ui_language_set', { lang });
  setLanguage(lang);
  return lang;
}

async function openManual(lang) {
  const shown = lang || I18N.lang;
  try {
    const m = await invoke('manual', { lang: shown });
    const body = $('manual-body');
    body.lang = shown;
    body.innerHTML = m.html; // made by the program from its own manual
    for (const h of body.querySelectorAll('h1, h2, h3')) h.tabIndex = -1;
    $('manual-toc').replaceChildren(...m.toc.filter((h) => h.level <= 2).map((h) => new Option(h.text, h.id)));
    $('manual-toc').lang = shown;
    const other = shown === 'en' ? 'th' : 'en';
    $('manual-other').dataset.lang = other;
    $('manual-other').textContent = other === 'en'
      ? (I18N.lang === 'en' ? 'Read in English' : 'อ่านฉบับภาษาอังกฤษ')
      : (I18N.lang === 'en' ? 'Read in Thai' : 'อ่านฉบับภาษาไทย');
    if (!$('manual-dialog').open) $('manual-dialog').showModal();
    body.scrollTop = 0;
    body.focus();
  } catch (e) { say(String(e)); }
}

function manualGo() {
  const h = document.getElementById($('manual-toc').value);
  if (h) { h.scrollIntoView({ block: 'start' }); h.focus(); }
}

async function start() {
  await applyLanguage((await invoke('settings_get')).settings.ui_language);
  showView(await invoke('settings_get'));
  $('manual').addEventListener('click', () => openManual());
  $('manual-other').addEventListener('click', () => openManual($('manual-other').dataset.lang));
  $('manual-toc').addEventListener('change', manualGo);
  $('manual-toc').addEventListener('keydown', (e) => { if (e.key === 'Enter') { e.preventDefault(); manualGo(); } });
  document.addEventListener('keydown', (e) => { if (e.key === 'F1' && !e.ctrlKey && !e.altKey) { e.preventDefault(); openManual(); } });
  $('open').addEventListener('click', openFile);
  $('save').addEventListener('click', saveFile);
  $('print').addEventListener('click', openPrint);
  $('settings').addEventListener('click', openSettings);
  $('tactile').addEventListener('click', openTactile);
  $('thai-music').addEventListener('change', convert);
  $('show-dots').addEventListener('change', render);

  const sf = $('settings-form');
  sf.embosser.addEventListener('change', () => fillPapers(sf, state.view));
  $('settings-dialog').addEventListener('close', () => { if ($('settings-dialog').returnValue === 'save') saveSettings(); });

  $('print-pages').addEventListener('input', planPrint);
  $('print-dialog').addEventListener('close', () => { if ($('print-dialog').returnValue === 'print') doPrint(); });

  $('t-pick').addEventListener('click', pickPicture);
  $('t-preview').addEventListener('click', previewPicture);
  $('t-copy').addEventListener('click', async () => {
    try { await navigator.clipboard.writeText($('t-marker').value); $('t-result').textContent = tx('คัดลอกเครื่องหมายแล้ว วางในเอกสารตรงที่ต้องการให้มีภาพ'); }
    catch (_) { $('t-marker').focus(); $('t-marker').select(); $('t-result').textContent = tx('เลือกเครื่องหมายไว้แล้ว กด Ctrl+C เพื่อคัดลอก'); }
  });
  $('t-brf').addEventListener('click', async () => {
    const path = await dialog.save({ defaultPath: tx('ภาพนูน.brf'), filters: [{ name: 'BRF', extensions: ['brf'] }] });
    if (path) await tactileOut(path);
  });
  $('t-print').addEventListener('click', () => tactileOut('print'));
  $('t-hires').addEventListener('click', async () => {
    try { $('t-result').textContent = await invoke('tactile_hires', { path: state.tactilePath, options: tactileOptions(), caption: $('t-caption').value, test: false }); }
    catch (e) { $('t-result').textContent = tx('ไม่สำเร็จ: {0}', e); }
  });
  $('t-test').addEventListener('click', async () => {
    try { $('t-result').textContent = await invoke('tactile_hires', { path: '', options: '', caption: '', test: true }); }
    catch (e) { $('t-result').textContent = tx('ไม่สำเร็จ: {0}', e); }
  });

  document.addEventListener('keydown', (e) => {
    if (!e.ctrlKey || e.altKey) return;
    const k = e.key.toLowerCase();
    if (k === 'o') { e.preventDefault(); openFile(); }
    else if (k === 's' && state.result) { e.preventDefault(); saveFile(); }
    else if (k === 'p' && state.result) { e.preventDefault(); openPrint(); }
    else if (k === 'g') { e.preventDefault(); openTactile(); }
    else if (k === ',') { e.preventDefault(); openSettings(); }
  });
  const first = await invoke('initial_file');
  state.origin = await invoke('initial_origin');
  if (first && /\.tbsbackup$/i.test(first)) {
    if (await dialog.ask(tx('ใช้การตั้งค่าและคำแก้จากไฟล์ {0} ไหม เครื่องพิมพ์ของเครื่องนี้ไม่ถูกเปลี่ยน', first.split(/[\\/]/).pop()), { title: tx('นำข้อมูลกลับ'), kind: 'info', okLabel: tx('นำข้อมูลกลับ'), cancelLabel: tx('ไม่ใช่') })) {
      try { say(await invoke('backup_restore', { path: first })); state.view = await invoke('settings_get'); showView(state.view); } catch (e) { say(String(e)); }
    }
  } else if (first) { state.path = first; await convert(); }
  const action = await invoke('initial_action');
  const asked = await invoke('initial_report');
  if (asked !== null) openReport(asked);
  const correct = await invoke('initial_correct');
  if (correct !== null) openFix(correct);
  if (action === 'manual') openManual();
  else if (action === 'settings') openSettings();
  else if (action === 'tactile') { const t = await invoke('initial_tactile'); if (t) await openTactileFor(t); else $('tactile-dialog').showModal(); }
  else if (action === 'editor') openEditor();
  else if (action === 'words') $('words').click();
  else if (action === 'open') openFile();
  else if (action === 'back') { if (state.result) showBack(); else { say(tx('เลือกไฟล์อักษรเบรลล์ (BRF, PEF) ที่จะแปลกลับเป็นตัวพิมพ์')); await openFile(); if (state.result) showBack(); } }
  setTimeout(() => checkUpdate(false), 4000);
}

// ───────── problem reports ─────────

const report = { want: '', made: null, keys: new Set(), chord: 0 };
const DOT = { KeyF: 1, KeyD: 2, KeyS: 3, KeyJ: 4, KeyK: 5, KeyL: 6, KeyA: 7, Semicolon: 8 };
const dotsOf = (c) => {
  const n = c.codePointAt(0) - 0x2800;
  if (n <= 0) return tx('ช่องว่าง');
  return tx('จุด {0}', [1, 2, 3, 4, 5, 6, 7, 8].filter((d) => n & (1 << (d - 1))).join(' '));
};

async function showWant(fromDots) {
  $('r-perkins').value = report.want;
  if (!fromDots) $('r-dots').value = report.want ? (await invoke('report_dots', { dots: report.want })).dots : '';
  report.made = null;
}

async function liveGot() {
  report.made = null;
  const text = $('r-text').value;
  try {
    const r = await invoke('report_translate', { rules: $('r-rules').value, text });
    $('r-got').textContent = r.cells ? tx('โปรแกรมแปลเป็น {0} ({1})', r.cells, r.dots) : '';
  } catch (e) { $('r-got').textContent = String(e); }
}

function reportKind() {
  const k = $('r-kind').value;
  $('r-word').hidden = !(k === 'translation' || k === 'back');
}

async function openReport(text) {
  const v = await invoke('settings_get');
  const sel = $('r-rules');
  sel.replaceChildren(...v.rules.map((c) => new Option(c.label, c.name)));
  sel.value = v.settings.rules;
  $('r-contact').value = await invoke('report_contact');
  const picked = text ?? window.getSelection().toString().trim();
  if (picked && !/[⠀-⣿]/.test(picked)) $('r-text').value = picked.slice(0, 300);
  $('r-status').textContent = '';
  reportKind();
  $('report-dialog').showModal();
  liveGot();
  ($('r-text').value ? $('r-perkins') : $('r-text')).focus();
}

async function makeReport() {
  if (report.made) return report.made;
  const k = $('r-kind').value;
  const word = k === 'translation' || k === 'back';
  if (word && !$('r-text').value.trim()) throw tx('พิมพ์คำที่แปลผิดก่อน');
  if (!word && !$('r-comment').value.trim()) throw tx('พิมพ์รายละเอียดก่อน');
  report.made = await invoke('report_make', { report: {
    kind: k, rules: $('r-rules').value, text: word ? $('r-text').value : '', context: word ? $('r-context').value : '',
    want: { cells: word ? report.want : '', dots: '' }, correct: word ? $('r-correct').value : '',
    comment: $('r-comment').value, contact: $('r-contact').value,
  } });
  $('r-preview').textContent = report.made.text;
  return report.made;
}

async function sendReport(how) {
  try {
    const m = await makeReport();
    let copied = false;
    try { await navigator.clipboard.writeText(m.text); copied = true; } catch (_) {}
    if (how !== 'copy') await invoke('open_url', { url: m[how] });
    const where = { mailto: tx('เปิดโปรแกรมอีเมลแล้ว ตรวจแล้วกดส่ง'), gmail: tx('เปิด Gmail แล้ว กด Ctrl+Enter เพื่อส่ง'), issue: tx('เปิดหน้า GitHub แล้ว กดปุ่ม Submit new issue'), copy: tx('คัดลอกรายงานแล้ว') }[how];
    $('r-status').textContent = where + (copied && how !== 'copy' ? tx(' รายงานฉบับเต็มอยู่ในคลิปบอร์ดด้วย ถ้าข้อความถูกตัดให้กด Ctrl+V วางต่อท้าย') : '') + tx(' บันทึกสำเนาไว้ที่ {0}', m.file);
  } catch (e) { $('r-status').textContent = tx('ไม่สำเร็จ: {0}', e); }
}

function reportEvents() {
  $('report').addEventListener('click', () => openReport());
  $('r-kind').addEventListener('change', () => { reportKind(); report.made = null; });
  $('r-rules').addEventListener('change', liveGot);
  $('r-text').addEventListener('input', liveGot);
  for (const id of ['r-context', 'r-correct', 'r-comment', 'r-contact']) $(id).addEventListener('input', () => { report.made = null; });
  const pk = $('r-perkins');
  // a chord is the dots held together; the cell is written when the last key is let go
  pk.addEventListener('keydown', (e) => {
    if (e.ctrlKey || e.altKey || e.metaKey) return;
    if (DOT[e.code]) { e.preventDefault(); report.keys.add(e.code); report.chord |= 1 << (DOT[e.code] - 1); return; }
    if (e.code === 'Space') { e.preventDefault(); report.want += '⠀'; $('r-perkins-said').textContent = tx('ช่องว่าง'); showWant(); return; }
    if (e.key === 'Backspace') {
      e.preventDefault();
      const cells = [...report.want];
      const gone = cells.pop();
      report.want = cells.join('');
      $('r-perkins-said').textContent = gone ? tx('ลบ {0}', dotsOf(gone)) : tx('ว่าง');
      showWant(); return;
    }
    if (e.key.length === 1) e.preventDefault();
  });
  pk.addEventListener('keyup', (e) => {
    if (!DOT[e.code]) return;
    e.preventDefault();
    report.keys.delete(e.code);
    if (report.keys.size === 0 && report.chord) {
      const c = String.fromCodePoint(0x2800 + report.chord);
      report.chord = 0;
      report.want += c;
      $('r-perkins-said').textContent = `${c} ${dotsOf(c)}`;
      showWant();
    }
  });
  pk.addEventListener('blur', () => { report.keys.clear(); report.chord = 0; });
  pk.addEventListener('paste', async (e) => {
    e.preventDefault();
    try { report.want += (await invoke('report_dots', { dots: e.clipboardData.getData('text') })).cells; showWant(); } catch (err) { $('r-perkins-said').textContent = String(err); }
  });
  $('r-dots').addEventListener('input', async () => {
    try { report.want = (await invoke('report_dots', { dots: $('r-dots').value })).cells; $('r-perkins-said').textContent = ''; showWant(true); }
    catch (e) { $('r-perkins-said').textContent = String(e); }
  });
  $('r-mail').addEventListener('click', () => sendReport('mailto'));
  $('r-gmail').addEventListener('click', () => sendReport('gmail'));
  $('r-github').addEventListener('click', () => sendReport('issue'));
  $('r-copy').addEventListener('click', () => sendReport('copy'));
  $('report-form').addEventListener('toggle', async (e) => { if (e.target.tagName === 'DETAILS' && e.target.open) { try { await makeReport(); } catch (err) { $('r-preview').textContent = String(err); } } }, true);
  document.addEventListener('keydown', (e) => {
    if (e.ctrlKey && e.shiftKey && !e.altKey && e.code === 'KeyR') { e.preventDefault(); openReport(); }
  }, true);
}

reportEvents();
proofEvents();
editorEvents();
batchEvents();
tactileEvents();
updateEvents();
wordsEvents();
for (const [id, key] of [['ocr-key-save', () => $('ocr-key').value], ['ocr-key-clear', () => '']]) {
  $(id).addEventListener('click', async () => {
    try { $('ocr-status').textContent = await invoke('ocr_key_save', { key: key() }); $('ocr-key').value = ''; }
    catch (e) { $('ocr-status').textContent = String(e); }
  });
}
$('backup-save').addEventListener('click', async () => {
  const p = await dialog.save({ defaultPath: await invoke('backup_name'), filters: [{ name: tx('ข้อมูลสำรอง Thai Braille Studio'), extensions: ['tbsbackup'] }] });
  if (!p) return;
  try { $('backup-status').textContent = await invoke('backup_save', { path: p }); } catch (e) { $('backup-status').textContent = String(e); }
});
$('backup-restore').addEventListener('click', async () => {
  const p = await dialog.open({ filters: [{ name: tx('ข้อมูลสำรอง Thai Braille Studio'), extensions: ['tbsbackup'] }] });
  if (!p) return;
  try {
    $('backup-status').textContent = await invoke('backup_restore', { path: p });
    state.view = await invoke('settings_get');
    showView(state.view);
    await fillPrinters($('settings-form'), state.view);
  } catch (e) { $('backup-status').textContent = String(e); }
});
$('ocr-test').addEventListener('click', async () => {
  $('ocr-status').textContent = tx('กำลังทดสอบ…');
  try { await saveSettingsQuietly(); $('ocr-status').textContent = await invoke('ocr_test'); } catch (e) { $('ocr-status').textContent = String(e); }
});
$('settings-form').formatting.addEventListener('change', (e) => { $('auto-rules').disabled = e.target.value !== 'custom'; });
start();
