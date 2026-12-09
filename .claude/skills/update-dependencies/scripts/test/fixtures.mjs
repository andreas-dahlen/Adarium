// Test fixtures, generated at test time in a temporary directory (references/helper.md#testing-the-helper).
// Nothing package.json-shaped is committed under ~/dev: the inventory's filesystem scan would find it.
//
// The base fixture is a small real pnpm workspace installed with pnpm 12.26.0 into an isolated
// store, cache and state. It's resolved "as of" 2023-01-01 (PNPM_CONFIG_REFERENCE_TIME), so later
// updates have something to move. Building it needs the network once; it's cached on disk.

import { spawnSync } from 'node:child_process'
import { createHash } from 'node:crypto'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'

export const HELPER = path.resolve(import.meta.dirname, '..', 'depstate.mjs')
const CACHE = path.join(os.tmpdir(), 'depstate-test-cache-v1')
export const PNPM = process.env.DEPSTATE_PNPM || 'pnpm'

export const isolatedEnv = () => ({
  ...process.env,
  XDG_DATA_HOME: path.join(CACHE, 'iso', 'data'),
  XDG_CACHE_HOME: path.join(CACHE, 'iso', 'cache'),
  XDG_STATE_HOME: path.join(CACHE, 'iso', 'state'),
  PNPM_HOME: path.join(CACHE, 'iso', 'pnpm-home'),
  PNPM_CONFIG_STORE_DIR: path.join(CACHE, 'iso', 'store'),
  GIT_CONFIG_NOSYSTEM: '1',
})

export function sh(cmd, args, { cwd, env = isolatedEnv(), allowFail = false } = {}) {
  const res = spawnSync(cmd, args, { cwd, env, stdio: ['ignore', 'pipe', 'pipe'], encoding: 'utf8', maxBuffer: 64 * 1024 * 1024 })
  if (res.error) throw res.error
  if (!allowFail && res.status !== 0) throw new Error(`${cmd} ${args.join(' ')} failed (${res.status}):\n${res.stdout}\n${res.stderr}`)
  return res
}

export function pnpmAvailable() {
  try {
    return sh(PNPM, ['--version'], { cwd: os.tmpdir() }).stdout.trim() === '12.26.0'
  } catch {
    return false
  }
}

const write = (file, text) => {
  fs.mkdirSync(path.dirname(file), { recursive: true })
  fs.writeFileSync(file, text)
}
const json = value => `${JSON.stringify(value, null, 2)}\n`

function git(dir, args) {
  return sh('git', ['-c', 'user.email=fixture@example.invalid', '-c', 'user.name=fixture', '-c', 'commit.gpgsign=false', ...args], { cwd: dir })
}

function buildBase(dir) {
  write(path.join(dir, 'package.json'), json({ private: true, packageManager: 'pnpm@12.26.0' }))
  write(path.join(dir, 'pnpm-workspace.yaml'), "packages:\n  - 'app'\n  - 'lib'\nstrictPeerDependencies: true\n")
  write(path.join(dir, 'app', 'package.json'), json({ name: 'app', version: '1.0.0', dependencies: { debug: '^4.3.1', lib: 'workspace:*', 'local-pkg': 'file:../vendor/local-pkg' } }))
  write(path.join(dir, 'app', 'src', 'index.js'), "export const app = 1\n")
  write(path.join(dir, 'lib', 'package.json'), json({ name: 'lib', version: '1.0.0', dependencies: { 'is-number': '^7.0.0' } }))
  write(path.join(dir, 'lib', 'index.js'), "export const lib = 1\n")
  write(path.join(dir, 'vendor', 'local-pkg', 'package.json'), json({ name: 'local-pkg', version: '0.1.0', main: 'index.js' }))
  write(path.join(dir, 'vendor', 'local-pkg', 'index.js'), 'module.exports = 1\n')
  write(path.join(dir, '.gitignore'), 'node_modules\nvendor/\n')
  write(path.join(dir, 'README.md'), 'fixture\n')
  sh(PNPM, ['install'], { cwd: dir, env: { ...isolatedEnv(), PNPM_CONFIG_REFERENCE_TIME: '2023-01-01T00:00:00Z' } })
  git(dir, ['init', '-q', '-b', 'main'])
  git(dir, ['add', '-A'])
  git(dir, ['commit', '-q', '-m', 'fixture base'])
}

// Returns the path of the cached, installed base fixture, building it if needed.
export function baseFixture() {
  const dir = path.join(CACHE, 'base')
  const done = path.join(CACHE, 'base.complete')
  if (fs.existsSync(done)) return dir
  fs.rmSync(dir, { recursive: true, force: true })
  fs.mkdirSync(dir, { recursive: true })
  buildBase(dir)
  fs.writeFileSync(done, new Date().toISOString())
  return dir
}

// The base fixture's dependency files after `pnpm update -r`, resolved in a copy without
// node_modules. Used to give the semantic diff a second state with real changes.
export function updatedDependencyFiles() {
  const dir = path.join(CACHE, 'updated')
  const done = path.join(CACHE, 'updated.complete')
  if (!fs.existsSync(done)) {
    const base = baseFixture()
    fs.rmSync(dir, { recursive: true, force: true })
    for (const rel of ['package.json', 'pnpm-workspace.yaml', 'pnpm-lock.yaml', 'app/package.json', 'lib/package.json', 'vendor/local-pkg/package.json', 'vendor/local-pkg/index.js']) {
      write(path.join(dir, rel), fs.readFileSync(path.join(base, rel)))
    }
    sh(PNPM, ['update', '-r', '--lockfile-only'], { cwd: dir, env: { ...isolatedEnv(), PNPM_CONFIG_REFERENCE_TIME: '2026-06-01T00:00:00Z' } })
    fs.writeFileSync(done, new Date().toISOString())
  }
  return dir
}

// Named fixtures for previews (stage 4). Each is a small git workspace whose lockfile is resolved
// "as of" a past date, with no node_modules: previews never install. They reproduce the
// investigated cases (pnpm-behaviour.md):
//   peer-conflict        F3: an in-range react-dom update conflicts with react ~18.2.0;
//                        `other` has a harmless ms update (Q17, Q18)
//   excluded-name        N2: ms is direct in `other` and transitive (via debug) in `app` (Q20)
//   auto-installed-peer  F4: react-dom and styled-components 4 without react; pnpm supplies react
//                        silently (Q17). Upgrading styled-components to 5 newly requires react-is,
//                        which the project doesn't declare either.
export const NAMED_FIXTURES = {
  'peer-conflict': {
    seed: '2023-01-01T00:00:00Z',
    projects: {
      app: { react: '~18.2.0', 'react-dom': '^18.2.0' },
      other: { ms: '^2.1.1' },
    },
  },
  'excluded-name': {
    seed: '2020-11-25T00:00:00Z',
    projects: {
      app: { debug: '^4.3.1' },
      other: { ms: '~2.1.1' },
    },
  },
  'auto-installed-peer': {
    seed: '2023-01-01T00:00:00Z',
    projects: {
      app: { 'react-dom': '^18.2.0', 'styled-components': '^4.4.1' },
    },
  },
  // Stage 6: projects with scripts whose outcomes are known in advance.
  //   app:  test passes; lint always fails the same way (a known failure); knip fails with a
  //         message naming the installed debug version, so updating debug changes the failure;
  //         build writes into dist/.
  //   lib:  type passes; test asserts is-number 7.x, so a downgrade is a regression.
  //   tools: test finds no tests (no coverage); build rewrites its own package.json when a
  //         MUTATE file exists (an invalid result).
  validation: {
    seed: '2023-01-01T00:00:00Z',
    projects: {
      app: { debug: '^4.3.1', lib: 'workspace:*' },
      lib: { 'is-number': '^7.0.0' },
      tools: {},
    },
    scripts: {
      app: { test: 'node test.js', lint: 'node lint.js', knip: 'node knip.js', build: 'node build.js' },
      lib: { type: 'node type.js', test: 'node test.js' },
      tools: { test: 'node notests.js', build: 'node mutate.js' },
    },
    files: {
      'app/test.js': "const d = require('debug'); require('lib'); if (typeof d !== 'function') process.exit(1); console.log('app ok')\n",
      'app/lint.js': "console.error('Error: lint: no configuration provided'); process.exit(1)\n",
      'app/knip.js': "console.error('Unused dependency check failed for debug ' + require('debug/package.json').version); process.exit(1)\n",
      'app/build.js': "const fs = require('fs'); fs.mkdirSync('dist', { recursive: true }); fs.writeFileSync('dist/out.txt', 'built')\n",
      'lib/index.js': "module.exports = require('is-number')\n",
      'lib/type.js': 'process.exit(0)\n',
      'lib/test.js': "const v = require('is-number/package.json').version\nif (!v.startsWith('7.')) { console.error('AssertionError: is-number ' + v + ' is not 7.x'); process.exit(1) }\nconsole.log('lib ok')\n",
      'tools/notests.js': "console.log('No test files found, exiting with code 1'); process.exit(1)\n",
      'tools/mutate.js': "const fs = require('fs'); if (fs.existsSync('MUTATE')) fs.appendFileSync('package.json', ' '); console.log('built')\n",
    },
  },
  // Stage 5: a workspace behind its ranges (debug 4.3.1, ms 2.1.2) whose tests pass before and
  // after the refresh, with a tracked notes.md to carry a pre-existing change.
  apply: {
    seed: '2020-11-25T00:00:00Z',
    projects: {
      app: { debug: '^4.3.1', lib: 'workspace:*' },
      lib: { ms: '~2.1.1' },
    },
    scripts: {
      app: { test: 'node test.js' },
      lib: { test: 'node test.js' },
    },
    files: {
      'app/test.js': "require('lib'); if (typeof require('debug') !== 'function') process.exit(1); console.log('app ok')\n",
      'lib/index.js': "module.exports = require('ms')\n",
      'lib/test.js': "if (require('ms')('1s') !== 1000) process.exit(1); console.log('lib ok')\n",
      'notes.md': 'notes\n',
    },
  },
  // Stage 6: a dependency with an install script that allowBuilds doesn't grant (Q9).
  'build-approval': {
    seed: '2023-01-01T00:00:00Z',
    projects: { app: { 'core-js': '^3.27.0' } },
  },
}

export function namedFixture(name) {
  const def = NAMED_FIXTURES[name]
  if (!def) throw new Error(`no fixture named ${name}`)
  // Keyed by the definition, so a changed definition builds a new fixture instead of reusing an old one.
  const key = createHash('sha256').update(JSON.stringify(def)).digest('hex').slice(0, 10)
  const dir = path.join(CACHE, `named-${name}-${key}`)
  const done = path.join(CACHE, `named-${name}-${key}.complete`)
  if (fs.existsSync(done)) return dir
  fs.rmSync(dir, { recursive: true, force: true })
  write(path.join(dir, 'package.json'), json({ private: true, packageManager: 'pnpm@12.26.0' }))
  write(path.join(dir, 'pnpm-workspace.yaml'), `packages:\n${Object.keys(def.projects).map(p => `  - '${p}'`).join('\n')}\nstrictPeerDependencies: true\n`)
  for (const [project, dependencies] of Object.entries(def.projects)) {
    const scripts = def.scripts?.[project]
    write(path.join(dir, project, 'package.json'), json({ name: project, version: '1.0.0', ...(scripts ? { scripts } : {}), dependencies }))
  }
  for (const [rel, text] of Object.entries(def.files ?? {})) write(path.join(dir, rel), text)
  write(path.join(dir, '.gitignore'), 'node_modules\n')
  sh(PNPM, ['install', '--lockfile-only'], { cwd: dir, env: { ...isolatedEnv(), PNPM_CONFIG_REFERENCE_TIME: def.seed } })
  git(dir, ['init', '-q', '-b', 'main'])
  git(dir, ['add', '-A'])
  git(dir, ['commit', '-q', '-m', `fixture ${name}`])
  fs.writeFileSync(done, new Date().toISOString())
  return dir
}

let counter = 0

export function cloneNamed(name, label = name) {
  const work = fs.mkdtempSync(path.join(os.tmpdir(), `depstate-${label}-${process.pid}-${counter++}-`))
  const root = path.join(work, 'ws')
  fs.cpSync(namedFixture(name), root, { recursive: true, verbatimSymlinks: true })
  return { work, root, state: path.join(work, 'state') }
}
// A private copy of the base fixture plus a private state directory for one test.
export function cloneFixture(label) {
  const work = fs.mkdtempSync(path.join(os.tmpdir(), `depstate-${label}-${process.pid}-${counter++}-`))
  const root = path.join(work, 'ws')
  fs.cpSync(baseFixture(), root, { recursive: true, verbatimSymlinks: true })
  const state = path.join(work, 'state')
  return { work, root, state }
}

export function runHelper(args, { state, env = {} } = {}) {
  const res = spawnSync(process.execPath, [HELPER, ...args], {
    env: { ...isolatedEnv(), DEPSTATE_STATE_DIR: state, DEPSTATE_PNPM: PNPM, ...env },
    stdio: ['ignore', 'pipe', 'pipe'],
    encoding: 'utf8',
    maxBuffer: 64 * 1024 * 1024,
  })
  let parsed = null
  try {
    parsed = JSON.parse(res.stdout)
  } catch {}
  return { status: res.status, stdout: res.stdout, stderr: res.stderr, json: parsed }
}

// A hash of everything under dir (files by content, symlinks by target text, directories),
// used to prove a command wrote nothing there.
export function treeHash(dir) {
  const h = createHash('sha256')
  const walk = rel => {
    const abs = path.join(dir, rel)
    const st = fs.lstatSync(abs)
    if (st.isSymbolicLink()) h.update(`L ${rel} ${fs.readlinkSync(abs)}\n`)
    else if (st.isFile()) h.update(`F ${rel} ${st.mode & 0o7777} ${createHash('sha256').update(fs.readFileSync(abs)).digest('hex')}\n`)
    else if (st.isDirectory()) {
      h.update(`D ${rel}\n`)
      for (const name of fs.readdirSync(abs).sort()) walk(rel ? `${rel}/${name}` : name)
    }
  }
  walk('')
  return h.digest('hex')
}

export { git, write, json }

// Environment for helper runs that build validation workspaces: the isolated test store, and the
// isolated pnpm cache passed through the reduced environment.
export const validationEnv = () => ({
  DEPSTATE_STORE_DIR: path.join(CACHE, 'iso', 'store'),
  DEPSTATE_TEST_PASSTHROUGH: 'XDG_CACHE_HOME,XDG_DATA_HOME,XDG_STATE_HOME,PNPM_HOME',
})
