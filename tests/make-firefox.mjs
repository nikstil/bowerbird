// Makes tests/data/firefox: a folder like the one Firefox has, with made-up websites and made-up values. No real browser is involved.
// node tests/make-firefox.mjs
import { DatabaseSync } from 'node:sqlite';
import fs from 'node:fs';
import path from 'node:path';
import os from 'node:os';
import { fileURLToPath } from 'node:url';
import { deflateSync, crc32 } from 'node:zlib';

const out = path.join(path.dirname(fileURLToPath(import.meta.url)), 'data', 'firefox');
const tmp = fs.mkdtempSync(path.join(os.tmpdir(), 'made-up-firefox-'));
const seen = Date.parse('2026-12-24T18:00:00Z'), far = Date.parse('2099-01-01T00:00:00Z');
fs.rmSync(out, { recursive: true, force: true });
fs.mkdirSync(path.join(out, 'Profiles', 'made-up'), { recursive: true });
fs.writeFileSync(path.join(out, 'profiles.ini'), '[Profile0]\nName=default-release\nIsRelative=1\nPath=Profiles/made-up\n\n[General]\nVersion=2\n');

/* ---------- What websites keep ---------- */
const file = path.join(tmp, 'cookies.sqlite');
const db = new DatabaseSync(file);
db.exec(`PRAGMA page_size = 1024; PRAGMA journal_mode = WAL; PRAGMA wal_autocheckpoint = 0; PRAGMA user_version = 17;
CREATE TABLE moz_cookies (id INTEGER PRIMARY KEY, originAttributes TEXT NOT NULL DEFAULT '', name TEXT, value TEXT, host TEXT, path TEXT, expiry INTEGER, lastAccessed INTEGER, creationTime INTEGER, isSecure INTEGER, isHttpOnly INTEGER, inBrowserElement INTEGER DEFAULT 0, sameSite INTEGER DEFAULT 0, schemeMap INTEGER DEFAULT 0, isPartitionedAttributeSet INTEGER DEFAULT 0, updateTime INTEGER, CONSTRAINT moz_uniqueid UNIQUE (name, host, path, originAttributes))`);
const put = db.prepare(`INSERT INTO moz_cookies (originAttributes, name, value, host, path, expiry, lastAccessed, creationTime, isSecure, isHttpOnly, sameSite, schemeMap, updateTime) VALUES (?, ?, ?, ?, '/', ?, ?, ?, ?, ?, ?, 2, 0)`);
// secure, hidden from the page, who may send it: 0 anyone, 1 links, 2 only the website, 256 it doesn't say
const add = (host, name, value, { days = 0, part = '', until = far, secure = 1, hidden = 1, same = 0 } = {}) =>
  put.run(part, name, value, host, until, (seen - days * 864e5) * 1000, (seen - 99 * 864e5) * 1000, secure, hidden, same);
const long = n => Array.from({ length: n }, (_, i) => 'abcdefghijklmnopqrstuvwxyz0123456789'[(i * 7 + (i >> 5)) % 36]).join('');
add('.spotify.com', 'sp_dc', 'the-older-one-0123456789');
add('.spotify.com', 'sp_key', long(40), { hidden: 0 });
add('.spotify.com', '_ga_ABC', 'GS1.1.1', { hidden: 0, secure: 0 });
add('.google.com', 'SID', long(60), { days: 1, hidden: 0, secure: 0 });
add('.google.com', '__Secure-1PSID', long(60), { days: 1 });
add('accounts.google.com', '__Host-GAPS', long(44), { days: 1 });
add('.youtube.com', 'LOGIN_INFO', long(80), { days: 1 });
add('github.com', 'user_session', long(48), { days: 2, same: 1 });
add('github.com', '__Host-user_session_same_site', long(48), { days: 2, same: 2 });
add('.github.com', 'logged_in', 'yes', { days: 2, same: 1 });
add('.pinterest.com', '_auth', '1', { days: 9 });
add('.pinterest.com', '_pinterest_sess', long(700), { days: 9 });
add('zoo.example', 'zoo_session', 'only-this-website-123', { days: 3, hidden: 0, same: 1 });
add('.zoo.example', 'zoo_token', 'and-all-below-it-456', { days: 3, hidden: 0 });
add('zoo.example', '__Host-zoo', 'with-a-strict-name-789', { days: 3, hidden: 0, same: 2 });
add('zoo.example', 'zoo_long', long(3500), { days: 3, same: 2 });
add('zoo.example', 'zoo_auth', long(30), { days: 3, same: 1 });
add('campfire-notes.example', 'remember_user', long(50), { days: 12, same: 256 });
// None of these belong in the list.
add('news.example', 'visitor_session_id', long(30));
add('news.example', 'theme', 'dark', { hidden: 0 });
add('old.example', 'auth_token', long(30), { until: seen - 5 * 864e5 });
add('forgotten.example', 'auth_token', long(30), { days: 300 });
add('.adverts.example', 'uid_token', long(30), { part: '^partitionKey=%28https%2Cspotify.com%29' });
add('bank.example', 'session', long(30), { part: '^userContextId=2' });
add('.discord.com', '__dcfduid', long(32));
add('.reddit.com', 'session_tracker', long(32), { hidden: 0 });
for (let i = 0; i < 160; i++) add(`page${i}.example`, `pref_${i}`, long(20 + i * 3 % 90), { hidden: 0, days: i });
db.exec('PRAGMA wal_checkpoint(TRUNCATE)');
// These are only in the second file, as if Firefox was still running.
db.prepare(`UPDATE moz_cookies SET value = ? WHERE name = 'sp_dc'`).run('the-newer-one-0123456789');
add('.soundcloud.com', 'oauth_token', long(36), { days: 4, hidden: 0 });
for (const e of ['', '-wal']) fs.copyFileSync(file + e, path.join(out, 'Profiles', 'made-up', 'cookies.sqlite' + e));
db.close();

/* ---------- Their pictures ---------- */
function png(size, at) {
  const raw = Buffer.alloc((size * 4 + 1) * size);
  for (let y = 0; y < size; y++) for (let x = 0; x < size; x++) raw.set(at(x / size, y / size), y * (size * 4 + 1) + 1 + x * 4);
  const part = (name, data) => {
    const b = Buffer.alloc(12 + data.length); b.writeUInt32BE(data.length, 0); b.write(name, 4, 'latin1'); data.copy(b, 8);
    b.writeUInt32BE(crc32(b.subarray(4, 8 + data.length)), 8 + data.length); return b;
  };
  const head = Buffer.alloc(13); head.writeUInt32BE(size, 0); head.writeUInt32BE(size, 4); head.set([8, 6, 0, 0, 0], 8);
  return Buffer.concat([Buffer.from('\x89PNG\r\n\x1a\n', 'latin1'), part('IHDR', head), part('IDAT', deflateSync(raw)), part('IEND', Buffer.alloc(0))]);
}
const disc = (r, g, b) => (x, y) => [r, g, b, Math.hypot(x - 0.5, y - 0.5) < 0.48 ? 255 : 0];
const icons = path.join(out, 'Profiles', 'made-up', 'favicons.sqlite');
const f = new DatabaseSync(icons);
f.exec(`PRAGMA page_size = 1024; PRAGMA journal_mode = WAL;
CREATE TABLE moz_icons ( id INTEGER PRIMARY KEY, icon_url TEXT NOT NULL, fixed_icon_url_hash INTEGER NOT NULL, width INTEGER NOT NULL DEFAULT 0, root INTEGER NOT NULL DEFAULT 0, color INTEGER, expire_ms INTEGER NOT NULL DEFAULT 0, flags INTEGER NOT NULL DEFAULT 0, data BLOB );
CREATE TABLE moz_pages_w_icons ( id INTEGER PRIMARY KEY, page_url TEXT NOT NULL, page_url_hash INTEGER NOT NULL );
CREATE TABLE moz_icons_to_pages ( page_id INTEGER NOT NULL, icon_id INTEGER NOT NULL, expire_ms INTEGER NOT NULL DEFAULT 0, PRIMARY KEY (page_id, icon_id), FOREIGN KEY (page_id) REFERENCES moz_pages_w_icons ON DELETE CASCADE, FOREIGN KEY (icon_id) REFERENCES moz_icons ON DELETE CASCADE ) WITHOUT ROWID`);
let page = 0, icon = 0;
const picture = (data, wide, pages) => {
  f.prepare('INSERT INTO moz_icons (id, icon_url, fixed_icon_url_hash, width, data) VALUES (?, ?, 1, ?, ?)').run(++icon, `https://pictures.example/${icon}`, wide, data);
  for (const p of pages) {
    f.prepare('INSERT INTO moz_pages_w_icons (id, page_url, page_url_hash) VALUES (?, ?, 1)').run(++page, p);
    f.prepare('INSERT INTO moz_icons_to_pages (page_id, icon_id) VALUES (?, ?)').run(page, icon);
  }
};
for (let i = 0; i < 300; i++) picture(Buffer.from('<svg/>'), 65535, [`https://page${i}.example/something/${i}`]);
picture(png(16, disc(30, 215, 96)), 16, ['https://open.spotify.com/1', 'https://open.spotify.com/2', 'https://open.spotify.com/3']);
picture(png(96, disc(30, 215, 96)), 96, ['https://open.spotify.com/4']);
picture(png(64, (x, y) => [230, 33, 23, Math.abs(x - 0.5) < 0.46 && Math.abs(y - 0.5) < 0.33 ? 255 : 0]), 64, ['https://www.youtube.com/watch']);
picture(png(64, disc(18, 18, 22)), 64, ['https://github.com/']);
picture(png(48, (x, y) => [240, 150 + 80 * x, 60 + 100 * y, 255]), 48, ['https://zoo.example/']);
f.exec('PRAGMA wal_checkpoint(TRUNCATE)');
f.close();
for (const e of ['-wal', '-shm']) fs.rmSync(icons + e, { force: true });
fs.rmSync(tmp, { recursive: true, force: true });
for (const n of fs.readdirSync(path.join(out, 'Profiles', 'made-up'))) console.log(n, fs.statSync(path.join(out, 'Profiles', 'made-up', n)).size);
