// Builds the backend DLL from crates/ping and puts it next to the pages in dist/. Other systems cross-compile with
// cargo-xwin, which needs the x86_64-pc-windows-msvc target and lld-link.
import { spawnSync } from 'node:child_process'
import { copyFileSync, mkdirSync } from 'node:fs'
import path from 'node:path'
import { fileURLToPath } from 'node:url'

const here = fileURLToPath(new URL('.', import.meta.url))
const root = path.resolve(here, '../..')
const target = 'x86_64-pc-windows-msvc'
const build = process.platform === 'win32' ? ['build'] : ['xwin', 'build']
const result = spawnSync(
  'cargo',
  [...build, '--locked', '--release', '--package', 'ping', '--lib', '--target', target],
  { cwd: root, stdio: 'inherit' },
)
if (result.error || result.status !== 0) throw result.error ?? new Error('Building the ping DLL failed')
const output = process.env.CARGO_TARGET_DIR
  ? path.resolve(root, process.env.CARGO_TARGET_DIR)
  : path.join(root, 'target')
mkdirSync(path.join(here, 'dist'), { recursive: true })
copyFileSync(path.join(output, target, 'release/mojito_ping.dll'), path.join(here, 'dist/mojito_ping.dll'))
