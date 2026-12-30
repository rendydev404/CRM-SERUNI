// Jalankan CRM di komputer sendiri: node tools/dev.mjs [--contoh]
//   --contoh   isi database lokal dengan data contoh (fiktif) dan akun admin@contoh.test
// Ctrl+C mematikan server. PostgreSQL tetap menyala; matikan dengan `node tools/pg/db.mjs stop`.
import {spawn, spawnSync} from 'node:child_process';
import {copyFileSync, existsSync} from 'node:fs';
import {dirname, join, resolve} from 'node:path';
import {fileURLToPath} from 'node:url';

const root = resolve(dirname(fileURLToPath(import.meta.url)), '..'), win = process.platform === 'win32', exe = win ? '.exe' : '';
const run = (cmd, args, cwd = root) => {
  const r = win && cmd !== process.execPath && cmd !== 'cargo' ? spawnSync('cmd', ['/c', cmd, ...args], {cwd, stdio: 'inherit'}) : spawnSync(cmd, args, {cwd, stdio: 'inherit'});
  if (r.status !== 0) process.exit(r.status || 1);
};
if (!existsSync(join(root, '.env'))) copyFileSync(join(root, '.env.example'), join(root, '.env'));
if (!existsSync(join(root, 'tools/pg/node_modules'))) run('npm', ['ci', '--prefix', 'tools/pg', '--no-audit', '--no-fund']);
run(process.execPath, ['tools/pg/db.mjs', 'start']);
if (!existsSync(join(root, 'web/node_modules'))) run('pnpm', ['install', '--frozen-lockfile'], join(root, 'web'));
if (!existsSync(join(root, 'web/dist/index.html'))) run('pnpm', ['build'], join(root, 'web'));
run('cargo', ['build']);
// Salinannya yang dijalankan: Windows mengunci .exe yang sedang berjalan, jadi `cargo build` berikutnya tidak gagal.
const bin = join(root, `target/debug/crm-dev${exe}`);
copyFileSync(join(root, `target/debug/crm${exe}`), bin);
const srv = spawn(bin, {cwd: root, stdio: 'inherit'});
srv.on('exit', c => process.exit(c ?? 0));
for (const s of ['SIGINT', 'SIGTERM']) process.on(s, () => srv.kill(s));

if (process.argv.includes('--contoh')) {
  for (let i = 0; i < 100; i++) {
    if (await fetch('http://127.0.0.1:8791/healthz').then(r => r.ok, () => false)) break;
    await new Promise(r => setTimeout(r, 200));
  }
  spawnSync(bin, ['buat-admin', 'admin@contoh.test', 'Admin Contoh'], {cwd: root, stdio: 'ignore', env: {...process.env, KATA_SANDI: 'contoh-crm-123'}});
  const r = spawnSync(process.execPath, ['tools/contoh.mjs'], {cwd: root, stdio: 'inherit'});
  if (r.status === 0) console.log('\nBuka http://localhost:8791, masuk dengan admin@contoh.test / contoh-crm-123');
}
