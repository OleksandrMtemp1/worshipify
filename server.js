import express from 'express';
import fs from 'fs/promises';
import path from 'path';
import { fileURLToPath } from 'url';

const __filename = fileURLToPath(import.meta.url);
const __dirname = path.dirname(__filename);

const SONGS_DIR = path.join(__dirname, 'songs');
const STYLES_DIR = path.join(SONGS_DIR, 'styles');
const TRASH_DIR = path.join(SONGS_DIR, 'trash');
const TRASH_STYLES_DIR = path.join(TRASH_DIR, 'styles');
const SETTINGS_DIR = path.join(__dirname, 'settings');
const SETTINGS_FILE = path.join(SETTINGS_DIR, 'settings.json');
const PRESETS_FILE = path.join(SETTINGS_DIR, 'presets.json');
const ORDER_FILE = path.join(SONGS_DIR, '_order.txt');

const DEFAULT_SETTINGS = {
  lang: 'en',
  visibleLines: 7,
  speed: 0.6,
  align: 'center',
  size: 1
};

const DEFAULT_PRESETS = {
  '1': { anim: 'drift', color: '#3f5578', color2: '#25395b', bgSpeed: 'medium' },
  '2': { anim: 'embers', color: '#c46a34', color2: '#5f2516', bgSpeed: 'medium' },
  '3': { anim: 'aurora', color: '#2b8a78', color2: '#284a7e', bgSpeed: 'medium' },
  '4': { anim: 'waves', color: '#3b6ea5', color2: '#1f365c', bgSpeed: 'medium' },
  '5': { anim: 'rays', color: '#9c7840', color2: '#332920', bgSpeed: 'slow' },
  '6': { anim: 'horizon', color: '#b45a3e', color2: '#2c3556', bgSpeed: 'slow' },
  '7': { anim: 'starfield', color: '#2a3d66', color2: '#12182b', bgSpeed: 'slow' },
  '8': { anim: 'xmas-candle', color: '#c97a32', color2: '#5a2818', bgSpeed: 'medium' },
  '9': { anim: 'xmas-snow', color: '#4d7399', color2: '#1d2f4a', bgSpeed: 'medium' }
};

const VALID_ANIMS = new Set([
  'drift', 'embers', 'aurora', 'rays', 'horizon', 'mist',
  'starfield', 'waves', 'dust', 'halo', 'rainfall', 'fireflies', 'vignette',
  'xmas-snow', 'xmas-star', 'xmas-candle'
]);

const VALID_BG_SPEEDS = new Set(['slow', 'medium', 'fast']);

function safeTitle(t) {
  return String(t || '')
    .replace(/[\\/:*?"<>|\u0000-\u001f]/g, ' ')
    .replace(/\s+/g, ' ')
    .trim()
    .replace(/[. ]+$/, '') || 'Untitled';
}

function safeFileName(name) {
  const base = path.basename(String(name || '')).replace(/\.txt$/i, '');
  return safeTitle(base) + '.txt';
}

function stylePathFor(dir, txtFile) {
  const rel = String(txtFile || '').replace(/\\/g, '/').replace(/\.txt$/i, '.json');
  return path.join(dir, ...rel.split('/'));
}

function normalizeSettings(raw = {}) {
  const lang = ['en', 'sk', 'uk'].includes(raw.lang) ? raw.lang : 'en';
  const visibleLines = [1, 3, 5, 7, 9].includes(Number(raw.visibleLines)) ? Number(raw.visibleLines) : 7;
  const speed = Math.min(2, Math.max(0.2, Number(raw.speed) || 0.6));
  const align = raw.align === 'left' ? 'left' : 'center';
  const size = Math.min(3.0, Math.max(0.5, Number(raw.size) || 1));
  return { lang, visibleLines, speed, align, size };
}

function hslToHex(h, s = 65, l = 48) {
  s /= 100; l /= 100;
  const k = n => (n + h / 30) % 12;
  const a = s * Math.min(l, 1 - l);
  const f = n => Math.round(255 * (l - a * Math.max(-1, Math.min(k(n) - 3, Math.min(9 - k(n), 1))))).toString(16).padStart(2, '0');
  return `#${f(0)}${f(8)}${f(4)}`;
}

function normalizeColor(rawColor, rawHue) {
  if (typeof rawColor === 'string') {
    const c = rawColor.trim().toLowerCase();
    if (c === 'auto') return 'auto';
    if (/^#[0-9a-f]{6}$/.test(c)) return c;
    if (/^#[0-9a-f]{3}$/.test(c)) return '#' + c[1] + c[1] + c[2] + c[2] + c[3] + c[3];
  }
  if (rawHue !== undefined && rawHue !== 'auto' && rawHue !== null) {
    const h = Math.max(0, Math.min(359, Number(rawHue) || 0));
    return hslToHex(h);
  }
  return 'auto';
}

function normalizeStyle(raw = {}) {
  const anim = VALID_ANIMS.has(raw.anim) ? raw.anim : 'drift';
  const color = normalizeColor(raw.color, raw.hue);
  let color2 = 'auto';
  if (typeof raw.color2 === 'string') {
    const c2 = raw.color2.trim().toLowerCase();
    if (c2 === 'auto') color2 = 'auto';
    else if (/^#[0-9a-f]{6}$/.test(c2)) color2 = c2;
    else if (/^#[0-9a-f]{3}$/.test(c2)) color2 = '#' + c2[1] + c2[1] + c2[2] + c2[2] + c2[3] + c2[3];
  } else if (color !== 'auto') {
    color2 = color;
  }
  const bgSpeed = VALID_BG_SPEEDS.has(raw.bgSpeed) ? raw.bgSpeed : 'medium';
  return { anim, color, color2, bgSpeed };
}

function normalizePresets(raw = {}) {
  const out = {};
  for (let i = 1; i <= 9; i++) {
    const k = String(i);
    out[k] = normalizeStyle(raw && raw[k] ? raw[k] : DEFAULT_PRESETS[k]);
  }
  return out;
}

async function ensureDirs() {
  await fs.mkdir(STYLES_DIR, { recursive: true });
  await fs.mkdir(TRASH_STYLES_DIR, { recursive: true });
  await fs.mkdir(SETTINGS_DIR, { recursive: true });
}

async function readSettings() {
  try {
    const raw = await fs.readFile(SETTINGS_FILE, 'utf8');
    return normalizeSettings(JSON.parse(raw));
  } catch {
    await fs.writeFile(SETTINGS_FILE, JSON.stringify(DEFAULT_SETTINGS, null, 2) + '\n', 'utf8').catch(() => {});
    return { ...DEFAULT_SETTINGS };
  }
}

async function readPresets() {
  try {
    const raw = await fs.readFile(PRESETS_FILE, 'utf8');
    return normalizePresets(JSON.parse(raw));
  } catch {
    const def = normalizePresets(DEFAULT_PRESETS);
    await fs.writeFile(PRESETS_FILE, JSON.stringify(def, null, 2) + '\n', 'utf8').catch(() => {});
    return def;
  }
}

const META_FILES = new Set(['_order.txt', '_poradie.txt']);
const SKIP_DIRS = new Set(['styles', 'trash']);

function isSafeTxtParam(rawName) {
  if (!rawName || typeof rawName !== 'string') return false;
  const norm = path.posix.normalize(rawName.replace(/\\/g, '/')).replace(/^\/+/, '');
  if (!norm || norm === '.' || norm === '..' || norm.startsWith('../') || norm.includes('/../')) return false;
  const base = path.posix.basename(norm);
  return !!base && /\.txt$/i.test(base) && !META_FILES.has(base.toLowerCase());
}

async function listTxtFiles(rootDir, curDir = rootDir, relPrefix = '') {
  const entries = await fs.readdir(curDir, { withFileTypes: true }).catch(() => []);
  const files = [];
  for (const entry of entries) {
    if (entry.name.startsWith('.')) continue;
    const full = path.join(curDir, entry.name);
    const rel = relPrefix ? `${relPrefix}/${entry.name}` : entry.name;
    let isDir = entry.isDirectory();
    let isFile = entry.isFile();
    if (!isDir && !isFile && entry.isSymbolicLink()) {
      try {
        const st = await fs.stat(full);
        isDir = st.isDirectory();
        isFile = st.isFile();
      } catch {
        continue;
      }
    }
    if (isDir) {
      if (relPrefix === '' && SKIP_DIRS.has(entry.name.toLowerCase())) continue;
      files.push(...await listTxtFiles(rootDir, full, rel));
    } else if (isFile && /\.txt$/i.test(entry.name) && !META_FILES.has(entry.name.toLowerCase())) {
      files.push(rel);
    }
  }
  return files;
}

async function resolveSafeDiskName(dir, rawName) {
  if (!isSafeTxtParam(rawName)) return null;
  const norm = path.posix.normalize(rawName.replace(/\\/g, '/')).replace(/^\/+/, '');
  const all = await listTxtFiles(dir);
  const exact = all.find((f) => f === norm);
  if (exact) return exact;
  const ci = all.find((f) => f.toLowerCase() === norm.toLowerCase());
  return ci || null;
}

async function readSongList(dir, stylesDir) {
  const files = await listTxtFiles(dir);
  const list = [];
  for (const rel of files) {
    try {
      const full = path.join(dir, ...rel.split('/'));
      const text = (await fs.readFile(full, 'utf8')).replace(/^\uFEFF/, '');
      let style = normalizeStyle({});
      try {
        const styleRaw = await fs.readFile(stylePathFor(stylesDir, rel), 'utf8');
        style = normalizeStyle(JSON.parse(styleRaw));
      } catch {}
      list.push({
        file: rel,
        title: path.posix.basename(rel).replace(/\.txt$/i, ''),
        text,
        style
      });
    } catch {}
  }
  return list;
}

async function uniqueFileName(dir, desiredName, ignoreName = null) {
  const existing = (await fs.readdir(dir).catch(() => [])).filter((f) => /\.txt$/i.test(f) && !META_FILES.has(f.toLowerCase()));
  const base = path.posix.basename(desiredName.replace(/\\/g, '/'), '.txt');
  let file = base + '.txt';
  let n = 2;
  const ignoreBase = ignoreName ? path.posix.basename(ignoreName.replace(/\\/g, '/')) : null;
  while (existing.some((f) => f.toLowerCase() === file.toLowerCase() && (!ignoreBase || f.toLowerCase() !== ignoreBase.toLowerCase()))) {
    file = `${base} ${n++}.txt`;
  }
  return file;
}

async function removeFromOrder(fileName) {
  if (!fileName) return;
  try {
    const raw = await fs.readFile(ORDER_FILE, 'utf8');
    const lines = raw.split(/\r?\n/).filter((f) => f && f.toLowerCase() !== fileName.toLowerCase());
    await fs.writeFile(ORDER_FILE, lines.join('\n') + (lines.length ? '\n' : ''), 'utf8');
  } catch {}
}

async function readWorkspace() {
  await ensureDirs();
  const settings = await readSettings();
  const presets = await readPresets();
  let order = [];
  try {
    const rawOrder = await fs.readFile(ORDER_FILE, 'utf8');
    order = rawOrder.split(/\r?\n/).filter(Boolean);
  } catch {}

  const songs = await readSongList(SONGS_DIR, STYLES_DIR);
  const rank = (f) => {
    const i = order.indexOf(f);
    return i < 0 ? Infinity : i;
  };
  songs.sort((a, b) => {
    const ra = rank(a.file), rb = rank(b.file);
    if (ra !== rb) return ra - rb;
    return a.title.localeCompare(b.title, undefined, { numeric: true });
  });

  const trash = await readSongList(TRASH_DIR, TRASH_STYLES_DIR);
  trash.sort((a, b) => a.title.localeCompare(b.title, undefined, { numeric: true }));

  return { settings, presets, songs, trash };
}

const app = express();
const PORT = Number(process.env.PORT) || 3000;

app.use(express.json({ limit: '2mb' }));

app.get('/api/workspace', async (_req, res) => {
  try {
    res.json(await readWorkspace());
  } catch {
    res.status(500).json({ error: 'Failed to read workspace' });
  }
});

app.put('/api/workspace/settings', async (req, res) => {
  try {
    await ensureDirs();
    const settings = normalizeSettings(req.body);
    await fs.writeFile(SETTINGS_FILE, JSON.stringify(settings, null, 2) + '\n', 'utf8');
    res.json({ settings });
  } catch {
    res.status(500).json({ error: 'Failed to save settings' });
  }
});

app.put('/api/workspace/presets', async (req, res) => {
  try {
    await ensureDirs();
    const presets = normalizePresets(req.body);
    await fs.writeFile(PRESETS_FILE, JSON.stringify(presets, null, 2) + '\n', 'utf8');
    res.json({ presets });
  } catch {
    res.status(500).json({ error: 'Failed to save presets' });
  }
});

app.put('/api/workspace/song', async (req, res) => {
  try {
    await ensureDirs();
    const { title, text, prevFile, style } = req.body || {};
    const prevDisk = prevFile ? await resolveSafeDiskName(SONGS_DIR, prevFile) : null;
    const subRel = prevDisk && prevDisk.includes('/') ? path.posix.dirname(prevDisk) : '';
    const targetTxtDir = subRel ? path.join(SONGS_DIR, ...subRel.split('/')) : SONGS_DIR;
    const base = safeTitle(title);
    const localName = await uniqueFileName(targetTxtDir, base + '.txt', prevDisk);
    const file = subRel ? `${subRel}/${localName}` : localName;

    const dstTxt = path.join(SONGS_DIR, ...file.split('/'));
    const dstStyle = stylePathFor(STYLES_DIR, file);
    await fs.mkdir(path.dirname(dstTxt), { recursive: true });
    await fs.mkdir(path.dirname(dstStyle), { recursive: true });

    if (prevDisk && prevDisk !== file) {
      await fs.rename(path.join(SONGS_DIR, ...prevDisk.split('/')), dstTxt).catch(() => {});
      await fs.rename(stylePathFor(STYLES_DIR, prevDisk), dstStyle).catch(() => {});
    }

    await fs.writeFile(dstTxt, String(text ?? ''), 'utf8');
    const cleanStyle = normalizeStyle(style);
    await fs.writeFile(dstStyle, JSON.stringify(cleanStyle, null, 2) + '\n', 'utf8');

    res.json({ file, style: cleanStyle });
  } catch {
    res.status(500).json({ error: 'Failed to save song' });
  }
});

async function handleDeleteSong(rawFile, res) {
  try {
    await ensureDirs();
    const diskFile = await resolveSafeDiskName(SONGS_DIR, rawFile);
    if (!diskFile) {
      return res.json({ ok: true, trashFile: null });
    }
    const srcTxt = path.join(SONGS_DIR, ...diskFile.split('/'));
    const srcStyle = stylePathFor(STYLES_DIR, diskFile);
    const trashFile = await uniqueFileName(TRASH_DIR, path.posix.basename(diskFile));
    const dstTxt = path.join(TRASH_DIR, trashFile);
    const dstStyle = stylePathFor(TRASH_STYLES_DIR, trashFile);

    await fs.rename(srcTxt, dstTxt);
    await fs.rename(srcStyle, dstStyle).catch(() => {});
    await removeFromOrder(diskFile);
    res.json({ ok: true, trashFile });
  } catch {
    res.status(500).json({ error: 'Failed to move song to trash' });
  }
}

app.delete('/api/workspace/song', (req, res) => handleDeleteSong(req.query.file, res));
app.delete('/api/workspace/song/:file', (req, res) => handleDeleteSong(req.params.file, res));

app.post('/api/workspace/trash/restore', async (req, res) => {
  try {
    await ensureDirs();
    const diskFile = await resolveSafeDiskName(TRASH_DIR, req.body?.file);
    if (!diskFile) {
      return res.status(404).json({ error: 'Trash file not found' });
    }
    const srcTxt = path.join(TRASH_DIR, ...diskFile.split('/'));
    const srcStyle = stylePathFor(TRASH_STYLES_DIR, diskFile);
    const restoredFile = await uniqueFileName(SONGS_DIR, path.posix.basename(diskFile));
    await fs.rename(srcTxt, path.join(SONGS_DIR, restoredFile));
    await fs.rename(srcStyle, stylePathFor(STYLES_DIR, restoredFile)).catch(() => {});
    res.json({ ok: true, file: restoredFile });
  } catch {
    res.status(500).json({ error: 'Failed to restore song from trash' });
  }
});

async function handleDeleteTrashItem(rawFile, res) {
  try {
    await ensureDirs();
    const diskFile = await resolveSafeDiskName(TRASH_DIR, rawFile);
    if (diskFile) {
      await fs.unlink(path.join(TRASH_DIR, ...diskFile.split('/'))).catch(() => {});
      await fs.unlink(stylePathFor(TRASH_STYLES_DIR, diskFile)).catch(() => {});
    }
    res.json({ ok: true });
  } catch {
    res.status(500).json({ error: 'Failed to delete song permanently' });
  }
}

app.delete('/api/workspace/trash/:file', (req, res) => handleDeleteTrashItem(req.params.file, res));

app.delete('/api/workspace/trash', async (req, res) => {
  if (req.query.file) return handleDeleteTrashItem(req.query.file, res);
  try {
    await ensureDirs();
    for (const f of await fs.readdir(TRASH_DIR)) {
      if (/\.txt$/i.test(f)) await fs.unlink(path.join(TRASH_DIR, f)).catch(() => {});
    }
    for (const f of await fs.readdir(TRASH_STYLES_DIR)) {
      if (/\.json$/i.test(f)) await fs.unlink(path.join(TRASH_STYLES_DIR, f)).catch(() => {});
    }
    res.json({ ok: true });
  } catch {
    res.status(500).json({ error: 'Failed to empty trash' });
  }
});

app.put('/api/workspace/order', async (req, res) => {
  try {
    await ensureDirs();
    const list = Array.isArray(req.body?.order)
      ? req.body.order.filter(isSafeTxtParam).map((f) => path.posix.normalize(f.replace(/\\/g, '/')).replace(/^\/+/, ''))
      : [];
    await fs.writeFile(ORDER_FILE, list.join('\n') + (list.length ? '\n' : ''), 'utf8');
    res.json({ ok: true });
  } catch {
    res.status(500).json({ error: 'Failed to save order' });
  }
});

app.use(express.static(__dirname));

app.use((_req, res) => {
  res.sendFile(path.join(__dirname, 'index.html'));
});

app.listen(PORT, '0.0.0.0', () => {
  console.log(`TimeOutLyrics running on http://0.0.0.0:${PORT}`);
});
