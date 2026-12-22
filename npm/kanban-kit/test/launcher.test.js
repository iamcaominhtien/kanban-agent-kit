'use strict';
const test = require('node:test');
const assert = require('node:assert');
const fs = require('fs');
const os = require('os');
const path = require('path');
const { spawnSync } = require('child_process');
const { binaryPath, olderBinary, PACKAGES } = require('../bin/kanban-kit.js');

const launcher = path.join(__dirname, '..', 'bin', 'kanban-kit.js');

test('each supported system names its package, and the binary inside it', () => {
  const seen = [];
  const resolve = (p) => {
    seen.push(p);
    return '/x/' + p;
  };
  assert.strictEqual(binaryPath('darwin', 'arm64', resolve), '/x/kanban-kit-darwin-arm64/bin/kanban-kit');
  assert.strictEqual(binaryPath('win32', 'x64', resolve), '/x/kanban-kit-windows-x64/bin/kanban-kit.exe');
  assert.strictEqual(Object.keys(PACKAGES).length, 4);
});

test('an unsupported system is told what it can do instead', () => {
  const e = binaryPath('linux', 'arm64', () => '');
  assert.ok(e instanceof Error);
  assert.match(e.message, /linux arm64/);
  assert.match(e.message, /cargo build --release/);
});

test('a missing platform package is told how npm skipped it', () => {
  const e = binaryPath('linux', 'x64', () => {
    throw new Error('nope');
  });
  assert.ok(e instanceof Error);
  assert.match(e.message, /kanban-kit-linux-x64/);
  assert.match(e.message, /omit=optional/);
});

test('a platform package of another version is reported, the same one is not', () => {
  const load = (platformVersion) => (p) => ({ version: p === '../package.json' ? '1.1.0' : platformVersion });
  assert.deepStrictEqual(olderBinary('darwin', 'arm64', load('1.0.0')), { got: '1.0.0', own: '1.1.0' });
  assert.strictEqual(olderBinary('darwin', 'arm64', load('1.1.0')), null);
  assert.strictEqual(
    olderBinary('darwin', 'arm64', () => {
      throw new Error('no such file');
    }),
    null
  );
});

// A fake platform package whose binary is a script: the launcher must pass the arguments,
// the exit code and KANBAN_KIT_NPM through.
test('the launcher runs the binary with its arguments and exit code', { skip: process.platform === 'win32' }, () => {
  const dir = fs.mkdtempSync(path.join(os.tmpdir(), 'kk-npm-'));
  try {
    const pkg = `kanban-kit-${process.platform}-${process.arch}`;
    const bin = path.join(dir, 'node_modules', 'kanban-kit', 'node_modules', pkg, 'bin');
    fs.mkdirSync(bin, { recursive: true });
    fs.writeFileSync(path.join(bin, '..', 'package.json'), JSON.stringify({ name: pkg, version: '1.0.0' }));
    fs.writeFileSync(path.join(bin, 'kanban-kit'), '#!/bin/sh\necho "args=$* npm=$KANBAN_KIT_NPM"\nexit 7\n', { mode: 0o644 });
    const copy = path.join(dir, 'node_modules', 'kanban-kit', 'bin');
    fs.mkdirSync(copy, { recursive: true });
    fs.copyFileSync(launcher, path.join(copy, 'kanban-kit.js'));
    const r = spawnSync(process.execPath, [path.join(copy, 'kanban-kit.js'), 'list', '--json'], { encoding: 'utf8' });
    assert.strictEqual(r.stdout.trim(), 'args=list --json npm=1');
    assert.strictEqual(r.status, 7);
  } finally {
    fs.rmSync(dir, { recursive: true, force: true });
  }
});
