// PostgreSQL 18 lokal untuk pengembangan. Pakai: node tools/pg/db.mjs start|stop|sql "<query>" [db]|drop <db>
import {spawnSync} from 'node:child_process';
import {existsSync, mkdirSync} from 'node:fs';
import {dirname, join, resolve} from 'node:path';
import {fileURLToPath} from 'node:url';
import pg from 'pg';

const here = dirname(fileURLToPath(import.meta.url)), root = resolve(here, '../..');
const bin = join(here, 'node_modules/@embedded-postgres/windows-x64/native/bin'), data = join(root, '.pgdata'), PORT = 55444;
const q = async (db, text) => {
  const c = new pg.Client(`postgres://postgres@127.0.0.1:${PORT}/${db}`);
  await c.connect();
  try {return await c.query(text)} finally {await c.end()}
};
const up = () => q('postgres', 'select 1').then(() => true, () => false);

async function start() {
  if (!(await up())) {
    if (!existsSync(data)) {
      const r = spawnSync(join(bin, 'initdb.exe'), ['-D', data, '-U', 'postgres', '-A', 'trust', '-E', 'UTF8', '--locale=C'], {encoding: 'utf8', windowsHide: true});
      if (r.status) throw new Error(r.stderr);
    }
    mkdirSync(join(root, '.logs'), {recursive: true});
    const opts = {port: PORT, listen_addresses: '127.0.0.1', shared_buffers: '128MB', max_connections: 80, fsync: 'off', synchronous_commit: 'off', full_page_writes: 'off'};
    // stdio 'ignore': dengan pipe, spawnSync menunggu proses postgres yang tidak pernah selesai.
    spawnSync(join(bin, 'pg_ctl.exe'), ['-D', data, '-l', join(root, '.logs/pg.log'), '-o', Object.entries(opts).map(([k, v]) => `-c ${k}=${v}`).join(' '), '-w', '-t', '20', 'start'], {stdio: 'ignore', windowsHide: true});
    for (let i = 0; i < 20 && !(await up()); i++) await new Promise(r => setTimeout(r, 250));
    if (!(await up())) throw new Error('PostgreSQL gagal menyala, lihat .logs/pg.log');
  }
  if (!(await q('postgres', "select 1 from pg_database where datname='crm_seruni'")).rowCount) await q('postgres', 'create database crm_seruni');
}

const [cmd, a, b] = process.argv.slice(2);
if (cmd === 'start') await start();
else if (cmd === 'stop') spawnSync(join(bin, 'pg_ctl.exe'), ['-D', data, '-m', 'fast', 'stop'], {stdio: 'inherit', windowsHide: true});
else if (cmd === 'sql') for (const x of [await q(b ?? 'crm_seruni', a)].flat()) console.log(x.rows?.length ? JSON.stringify(x.rows, null, 1) : `${x.command} ${x.rowCount ?? ''}`);
else if (cmd === 'drop' && a) {await q('postgres', `drop database if exists "${a}" with (force)`); console.log('dihapus', a)}
else console.log('start | stop | sql "<query>" [db] | drop <db>');
process.exit(0);
