import { execFileSync } from 'node:child_process';
import { copyFileSync, existsSync } from 'node:fs';
import { dirname, join, resolve } from 'node:path';
import process from 'node:process';
import { fileURLToPath } from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..');
const manifest = join(root, 'native', 'Cargo.toml');

execFileSync('cargo', ['build', '--release', '--manifest-path', manifest, '-p', 'baileys-node'], {
    stdio: 'inherit'
});

const nama = process.platform === 'win32'
    ? 'baileys_node.dll'
    : process.platform === 'darwin' ? 'libbaileys_node.dylib' : 'libbaileys_node.so';
const sumber = join(root, 'native', 'target', 'release', nama);
if (!existsSync(sumber)) {
    throw new Error(`Hasil build tidak ditemukan: ${sumber}`);
}
const tujuan = join(root, 'native', 'baileys-node.node');
copyFileSync(sumber, tujuan);
console.log(`[rust] ${tujuan}`);
