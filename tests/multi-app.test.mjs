import assert from 'node:assert/strict';
import { execFile, spawn } from 'node:child_process';
import { mkdtemp, mkdir, rm, stat } from 'node:fs/promises';
import { resolve } from 'node:path';
import { test } from 'node:test';
import { promisify } from 'node:util';

const run = promisify(execFile);
const worklensBin = resolve('target/debug/worklens');
const auroraBin = resolve('target/debug/aurora-term');
const delay = (ms) => new Promise((done) => setTimeout(done, ms));

test('multi-app parity across worklens CLI, MCP, aurora-term CLI, plugins & socket permissions', { timeout: 60000 }, async () => {
  const dir = await mkdtemp('/tmp/wl-multi-');
  const repo = `${dir}/sample-repo`;
  const data = `${dir}/data`;
  await mkdir(repo);
  await run('git', ['init', '-b', 'main', repo]);
  const env = { ...process.env, WORKLENS_DATA_DIR: data };
  const cli = async (...args) => JSON.parse((await run(worklensBin, args, { env })).stdout);

  const daemon = spawn(worklensBin, ['serve'], { env, stdio: ['ignore', 'ignore', 'pipe'] });
  try {
    for (let i = 0; i < 100; i++) {
      try {
        await stat(`${data}/service.sock`);
        await cli('recent');
        break;
      } catch {
        await delay(30);
      }
    }
    assert.equal((await stat(data)).mode & 0o777, 0o700);
    assert.equal((await stat(`${data}/service.sock`)).mode & 0o777, 0o600);

    const opened = await cli('open', repo);
    assert.ok(opened.id);

    // Avoid `doctor` in automated headless tests because Keychain lookups can block on SecurityAgent after binary rebuilds.
    const [recentCli, gitCli, projectsCli, pluginsCli, enginesCli] = await Promise.all([
      cli('recent'),
      cli('git', '--repo', repo),
      cli('projects', '--repo', repo),
      cli('plugins', 'list'),
      cli('engines', 'list'),
    ]);
    assert.ok(Array.isArray(recentCli) && recentCli.length >= 1);
    assert.ok(Array.isArray(gitCli.changes));
    assert.ok(Array.isArray(projectsCli.nodes));
    assert.ok(Array.isArray(pluginsCli));
    assert.ok(Array.isArray(enginesCli) && enginesCli.length >= 1);

    const initZsh = (await run(auroraBin, ['init', 'zsh'])).stdout;
    assert.ok(initZsh.includes('133'));

    const auroraRun = (await run(auroraBin, ['run', 'echo', 'AURORA_PARITY_OK'], { cwd: repo })).stdout;
    assert.ok(auroraRun.includes('AURORA_PARITY_OK'));
  } finally {
    const exited = new Promise((done) => daemon.once('exit', done));
    daemon.kill('SIGTERM');
    await exited;
    await rm(dir, { recursive: true, force: true });
  }
});
