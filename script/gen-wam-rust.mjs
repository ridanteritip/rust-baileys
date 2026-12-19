#!/usr/bin/env node
// Generate native/crates/baileys-core/src/wam_constants.rs dari src/WAM/constants.js
// Jalankan: node script/gen-wam-rust.mjs
import { writeFileSync } from 'node:fs';
import { dirname, join } from 'node:path';
import { fileURLToPath } from 'node:url';
import { FLAG_BYTE, FLAG_EVENT, FLAG_EXTENDED, FLAG_FIELD, FLAG_GLOBAL, WEB_EVENTS, WEB_GLOBALS } from '../src/WAM/constants.js';

const root = join(dirname(fileURLToPath(import.meta.url)), '..');

const esc = (text) => {
    const out = [];
    for (const ch of String(text)) {
        const code = ch.codePointAt(0);
        if (ch === '\\') out.push('\\\\');
        else if (ch === '"') out.push('\\"');
        else if (code < 0x20 || code === 0x7f) out.push('\\u{' + code.toString(16) + '}');
        else out.push(ch);
    }
    return '"' + out.join('') + '"';
};

let out = '';
out += '//! Tabel WAM (WhatsApp Web analytics) — dihasilkan oleh `script/gen-wam-rust.mjs`\n';
out += '//! dari `src/WAM/constants.js`. Jangan edit manual.\n\n';
out += `pub const FLAG_BYTE: u8 = ${FLAG_BYTE};\n`;
out += `pub const FLAG_EVENT: u8 = ${FLAG_EVENT};\n`;
out += `pub const FLAG_EXTENDED: u8 = ${FLAG_EXTENDED};\n`;
out += `pub const FLAG_FIELD: u8 = ${FLAG_FIELD};\n`;
out += `pub const FLAG_GLOBAL: u8 = ${FLAG_GLOBAL};\n\n`;
out += "pub struct WamEventDef {\n    pub name: &'static str,\n    pub id: u32,\n    pub weight: u32,\n    pub props: &'static [(&'static str, u32)],\n}\n\n";
out += 'pub static WAM_GLOBALS: &[(&str, u32)] = &[\n';
for (const g of WEB_GLOBALS) {
    out += `    (${esc(g.name)}, ${g.id}),\n`;
}
out += '];\n\n';
out += 'pub static WAM_EVENTS: &[WamEventDef] = &[\n';
for (const e of WEB_EVENTS) {
    const props = Object.entries(e.props).map(([k, v]) => `(${esc(k)}, ${v[0]})`).join(', ');
    out += `    WamEventDef { name: ${esc(e.name)}, id: ${e.id}, weight: ${e.weight}, props: &[${props}] },\n`;
}
out += '];\n';

writeFileSync(join(root, 'native/crates/baileys-core/src/wam_constants.rs'), out);
console.log('wam_constants.rs:', out.length, 'bytes,', WEB_EVENTS.length, 'events,', WEB_GLOBALS.length, 'globals');
