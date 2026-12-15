// Thai Braille Studio: the window. The translation runs in the program (src/main.rs).
'use strict';

const { invoke } = window.__TAURI__.core;
const dialog = window.__TAURI__.dialog;
const $ = (id) => document.getElementById(id);

const state = { path: null, result: null };
const KIND = { text: 'ข้อความ', music: 'โน้ตดนตรีสากล', 'thai-music': 'โน้ตไทย' };

function say(text) { $('status').textContent = text; }

function settings() {
  const num = (id, lo, hi, def) => {
    const v = parseInt($(id).value, 10);
    return Number.isFinite(v) ? Math.min(hi, Math.max(lo, v)) : def;
  };
  return {
    set: $('set').value,
    width: num('width', 10, 100, 40),
    lines: num('lines', 3, 60, 25),
    thaiMusic: $('thai-music').checked,
  };
}

function render() {
  const main = $('pages');
  main.replaceChildren();
  const r = state.result;
  if (!r) return;
  const pages = $('show-dots').checked ? r.dots : r.pages;
  pages.forEach((page, i) => {
    const sec = document.createElement('section');
    sec.className = 'page';
    const h = document.createElement('h2');
    h.id = `page-${i + 1}`;
    h.textContent = `หน้า ${i + 1} จาก ${pages.length}`;
    sec.setAttribute('aria-labelledby', h.id);
    const pre = document.createElement('pre');
    pre.className = $('show-dots').checked ? 'dots' : 'braille';
    pre.textContent = page.join('\n');
    sec.append(h, pre);
    main.append(sec);
  });
}

async function convert() {
  if (!state.path) return;
  const s = settings();
  say('กำลังแปล…');
  try {
    const r = await invoke('convert', { path: state.path, set: s.set, width: s.width, lines: s.lines, thaiMusic: s.thaiMusic });
    state.result = r;
    render();
    document.title = `${r.name} — Thai Braille Studio`;
    $('save').disabled = $('save-txt').disabled = false;
    say(`แปล ${r.name} (${KIND[r.kind]}) แล้ว ได้ ${r.pages.length} หน้า`);
  } catch (e) {
    state.result = null;
    render();
    $('save').disabled = $('save-txt').disabled = true;
    say(`แปลไม่สำเร็จ: ${e}`);
  }
}

async function openFile() {
  const path = await dialog.open({
    multiple: false,
    directory: false,
    filters: [
      { name: 'ไฟล์ที่แปลได้', extensions: ['txt', 'md', 'musicxml', 'xml', 'mxl', 'abc'] },
      { name: 'โน้ตดนตรี', extensions: ['musicxml', 'xml', 'mxl', 'abc'] },
      { name: 'ข้อความ', extensions: ['txt', 'md'] },
      { name: 'ทุกไฟล์', extensions: ['*'] },
    ],
  });
  if (!path) return;
  state.path = path;
  await convert();
  $('pages').focus();
}

async function saveFile(format) {
  if (!state.result) return;
  const base = state.result.name.replace(/\.[^.]+$/, '');
  const path = await dialog.save({
    defaultPath: `${base}.${format}`,
    filters: format === 'brf'
      ? [{ name: 'อักษรเบรลล์สำหรับเครื่องพิมพ์ (BRF)', extensions: ['brf'] }]
      : [{ name: 'ข้อความอักษรเบรลล์ (Unicode)', extensions: ['txt'] }],
  });
  if (!path) return;
  try {
    await invoke('save', { path, pages: state.result.pages, format });
    say(`บันทึก ${path} แล้ว`);
  } catch (e) {
    say(`บันทึกไม่สำเร็จ: ${e}`);
  }
}

async function start() {
  const choices = await invoke('choices');
  for (const c of choices) {
    const o = document.createElement('option');
    o.value = c.name;
    o.textContent = c.label;
    $('set').append(o);
  }
  $('open').addEventListener('click', openFile);
  $('save').addEventListener('click', () => saveFile('brf'));
  $('save-txt').addEventListener('click', () => saveFile('txt'));
  $('settings').addEventListener('submit', (e) => e.preventDefault());
  for (const id of ['set', 'width', 'lines', 'thai-music']) $(id).addEventListener('change', convert);
  $('show-dots').addEventListener('change', render);
  document.addEventListener('keydown', (e) => {
    if (!e.ctrlKey || e.altKey) return;
    const k = e.key.toLowerCase();
    if (k === 'o') { e.preventDefault(); openFile(); }
    if (k === 's' && state.result) { e.preventDefault(); saveFile('brf'); }
  });
  // a file the program was opened with (double-click on a score)
  const first = await invoke('initial_file');
  if (first) { state.path = first; await convert(); }
}

start();
