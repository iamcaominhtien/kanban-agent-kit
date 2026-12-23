#!/usr/bin/env node
'use strict';
// Runs the kanban-kit binary that npm installed for this system (one optional package each).

const PACKAGES = {
  'darwin-arm64': 'kanban-kit-darwin-arm64',
  'darwin-x64': 'kanban-kit-darwin-x64',
  'linux-x64': 'kanban-kit-linux-x64',
  'win32-x64': 'kanban-kit-windows-x64',
};

// The path of the binary, or an Error that says what to do. `resolve` is require.resolve.
function binaryPath(platform, arch, resolve) {
  const pkg = PACKAGES[`${platform}-${arch}`];
  if (!pkg) {
    return new Error(
      `kanban-kit has no build for ${platform} ${arch} (it has ${Object.keys(PACKAGES).join(', ')}). ` +
        'Build it from https://github.com/iamcaominhtien/kanban-agent-kit with `cargo build --release`.'
    );
  }
  const exe = platform === 'win32' ? 'kanban-kit.exe' : 'kanban-kit';
  try {
    return resolve(`${pkg}/bin/${exe}`);
  } catch (_) {
    return new Error(
      `the package ${pkg} is not installed. npm skips it when optional dependencies are turned off ` +
        '(--omit=optional, or a lockfile made on another system): reinstall kanban-kit without that.'
    );
  }
}

// The version of the platform package when it is not this package's own, else null: a release
// reaches npm before every platform is built, and until then npm installs the one before.
// `load` is require.
function olderBinary(platform, arch, load) {
  try {
    const own = load('../package.json').version;
    const got = load(`${PACKAGES[`${platform}-${arch}`]}/package.json`).version;
    return got === own ? null : { got, own };
  } catch (_) {
    return null;
  }
}

function main() {
  const bin = binaryPath(process.platform, process.arch, require.resolve);
  if (bin instanceof Error) {
    process.stderr.write(`kanban-kit: ${bin.message}\n`);
    process.exit(1);
  }
  const old = olderBinary(process.platform, process.arch, require);
  if (old) {
    process.stderr.write(
      `kanban-kit: this is the ${old.got} binary, not ${old.own}: this system's ${old.own} build was not on npm ` +
        'when it was installed. Run `npm i -g kanban-kit` to get it.\n'
    );
  }
  if (process.platform !== 'win32') {
    try {
      require('fs').chmodSync(bin, 0o755);
    } catch (_) {
      // a read-only install is fine when the binary can already run
    }
  }
  const { spawnSync } = require('child_process');
  // KANBAN_KIT_NPM tells the binary it was started by this launcher: a hook or a skill must
  // name the binary, not `npx`'s cache or this script.
  const r = spawnSync(bin, process.argv.slice(2), {
    stdio: 'inherit',
    env: Object.assign({}, process.env, { KANBAN_KIT_NPM: '1' }),
  });
  if (r.error) {
    process.stderr.write(`kanban-kit: cannot run ${bin}: ${r.error.message}\n`);
    process.exit(1);
  }
  if (r.signal) {
    process.kill(process.pid, r.signal);
    return;
  }
  process.exit(r.status === null ? 1 : r.status);
}

if (require.main === module) {
  main();
}
module.exports = { binaryPath, olderBinary, PACKAGES };
