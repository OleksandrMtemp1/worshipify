import fs from 'node:fs/promises';
import path from 'node:path';
import { fileURLToPath } from 'node:url';

const __dirname = path.dirname(fileURLToPath(import.meta.url));
const root = path.resolve(__dirname, '..');
const dist = path.join(root, 'dist');

await fs.rm(dist, { recursive: true, force: true });
await fs.mkdir(dist, { recursive: true });
await fs.copyFile(path.join(root, 'index.html'), path.join(dist, 'index.html'));

const publicDir = path.join(root, 'public');
try {
  const st = await fs.stat(publicDir);
  if (st.isDirectory()) {
    await fs.cp(publicDir, path.join(dist, 'public'), { recursive: true });
  }
} catch {}

console.log('Prepared dist/index.html for Tauri');
