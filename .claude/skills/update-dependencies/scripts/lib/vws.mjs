// Validation workspaces (references/validation.md): a disposable copy of the workspace, installed
// fresh from a run state's dependency files, in which the target matrix runs. Everything here
// runs in the reduced environment the isolation boundary was proven with; nothing runs in ~/dev.

import { spawnSync } from 'node:child_process'
import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { refused, usageError } from './errors.mjs'
import { sourceFiles } from './git.mjs'
import { expectedStoreDirs, pnpmSkillLinkNames } from './installed.mjs'
import { readModulesYaml, stripPeerSuffix } from './modules-yaml.mjs'
import { isInside } from './paths.mjs'
import { VERIFIED_PNPM_VERSION, pnpmBinary } from './pnpm.mjs'
import { atomicWrite, atomicWriteJson, sha256, sortStrings } from './util.mjs'

const LABEL = /^[A-Za-z0-9][A-Za-z0-9._-]{0,47}$/
export const TARGET_TIMEOUT_MS = Number(process.env.DEPSTATE_TARGET_TIMEOUT_MS || 15 * 60 * 1000)

export function checkLabel(label) {
  if (!LABEL.test(label) || label.includes('..')) throw usageError(`invalid validation label ${label}`)
  return label
}

export const vwsPaths = (runDir, label) => {
  const dir = path.join(runDir, 'validation', checkLabel(label))
  return { dir, ws: path.join(dir, 'ws'), logs: path.join(dir, 'logs'), results: path.join(dir, 'results.json'), manifest: path.join(dir, 'vws.json') }
}

export const storeDir = () => process.env.DEPSTATE_STORE_DIR || path.join(os.homedir(), '.cache', 'claude-update-dependencies', 'store')

// --- the reduced environment (validation.md, condition 2) ---

function which(cmd) {
  for (const dir of (process.env.PATH || '').split(':')) {
    const p = path.join(dir, cmd)
    try {
      fs.accessSync(p, fs.constants.X_OK)
      return p
    } catch {}
  }
  return null
}

// A private bin/ in the run directory holding only node, npm and pnpm.
export function ensurePrivateBin(runDir) {
  const bin = path.join(runDir, 'bin')
  const node = fs.realpathSync(process.execPath)
  const npm = path.join(path.dirname(process.execPath), 'npm')
  const pnpmPath = process.env.DEPSTATE_PNPM || which('pnpm')
  if (!pnpmPath) throw refused('no pnpm binary found (set DEPSTATE_PNPM)')
  const want = { node, npm: fs.existsSync(npm) ? npm : null, pnpm: fs.realpathSync(pnpmPath) }
  fs.mkdirSync(bin, { recursive: true })
  for (const [name, target] of Object.entries(want)) {
    if (!target) continue
    const link = path.join(bin, name)
    let current = null
    try {
      current = fs.readlinkSync(link)
    } catch {}
    if (current !== target) {
      if (current !== null) throw refused(`${link} points to ${current}, expected ${target}; inspect the run's bin/ by hand`)
      fs.symlinkSync(target, link)
    }
  }
  for (const name of fs.readdirSync(bin)) if (!(name in want)) throw refused(`unexpected entry in ${bin}: ${name}`)
  return { bin, node }
}

// Variables tests may pass through (their isolated pnpm cache); empty in normal use.
const passthrough = () => (process.env.DEPSTATE_TEST_PASSTHROUGH || '').split(',').filter(Boolean)

export function reducedEnv(ws, bin) {
  const env = {
    HOME: os.homedir(),
    LANG: 'C.UTF-8',
    TERM: 'dumb',
    PATH: `${bin}:/usr/bin:/bin`,
    PNPM_CONFIG_STORE_DIR: storeDir(),
    PNPM_CONFIG_MINIMUM_RELEASE_AGE_STRICT: 'true',
    PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN: 'error',
    NX_WORKSPACE_ROOT_PATH: ws,
    NX_DAEMON: 'false',
    NX_NO_CLOUD: 'true',
    NX_SKIP_NX_CACHE: 'true',
  }
  for (const key of passthrough()) if (process.env[key] !== undefined) env[key] = process.env[key]
  return env
}

export function runIn(ws, env, cmd, args, { timeout = TARGET_TIMEOUT_MS } = {}) {
  const started = Date.now()
  const res = spawnSync(cmd, args, { cwd: ws, env, stdio: ['ignore', 'pipe', 'pipe'], encoding: 'utf8', maxBuffer: 256 * 1024 * 1024, timeout })
  return {
    status: res.status,
    timedOut: res.error?.code === 'ETIMEDOUT' || (res.signal === 'SIGTERM' && Date.now() - started >= timeout),
    output: `${res.stdout ?? ''}${res.stderr ?? ''}`,
    durationMs: Date.now() - started,
    error: res.error && res.error.code !== 'ETIMEDOUT' ? res.error.message : null,
  }
}

// --- building the workspace ---

// files: Map(rel -> Buffer) of the state's dependency files. Source comes from the live workspace,
// which the caller has checked matches the baseline.
export function createWorkspace({ runDir, label, root, files, fileTargets }) {
  const p = vwsPaths(runDir, label)
  if (isInside(p.dir, root)) throw refused('validation workspaces must be outside the workspace')
  fs.mkdirSync(path.dirname(p.dir), { recursive: true })
  try {
    fs.mkdirSync(p.dir)
  } catch (err) {
    if (err.code === 'EEXIST') throw refused(`validation workspace ${label} already exists; it's never overwritten (use a new label)`)
    throw err
  }
  fs.mkdirSync(p.ws)
  const source = sourceFiles(root).filter(rel => !files.has(rel))
  for (const rel of source) {
    const from = path.join(root, rel)
    const to = path.join(p.ws, rel)
    const st = fs.lstatSync(from, { throwIfNoEntry: false })
    if (!st) continue // listed by git but deleted in the working tree: absent here too
    fs.mkdirSync(path.dirname(to), { recursive: true })
    if (st.isSymbolicLink()) fs.symlinkSync(fs.readlinkSync(from), to)
    else fs.copyFileSync(from, to)
  }
  for (const [rel, content] of files) {
    const to = path.join(p.ws, rel)
    fs.mkdirSync(path.dirname(to), { recursive: true })
    atomicWrite(to, content)
  }
  // file: targets are copied as recorded (their package.json comes from the state's files);
  // Nx's launcher state is copied so `./nx` works without installing anything.
  const copied = []
  for (const t of fileTargets) {
    fs.cpSync(path.join(root, t.dir), path.join(p.ws, t.dir), { recursive: true, verbatimSymlinks: true, force: false, errorOnExist: false })
    if (files.has(t.packageJson)) atomicWrite(path.join(p.ws, t.packageJson), files.get(t.packageJson))
    copied.push(t.dir)
  }
  for (const rel of ['.nx/nxw.js', '.nx/installation']) {
    if (fs.existsSync(path.join(root, rel))) {
      fs.cpSync(path.join(root, rel), path.join(p.ws, rel), { recursive: true, verbatimSymlinks: true })
      copied.push(rel)
    }
  }
  return { ...p, sourceCount: source.length, copied }
}

// --- file snapshots, to see what a step writes ---

export function snapshotFiles(ws) {
  const out = new Map()
  const walk = rel => {
    for (const e of fs.readdirSync(path.join(ws, rel), { withFileTypes: true })) {
      const r = rel ? `${rel}/${e.name}` : e.name
      if (e.name === 'node_modules' || r === '.nx') continue
      if (e.isDirectory()) walk(r)
      else if (e.isSymbolicLink()) out.set(r, `link:${fs.readlinkSync(path.join(ws, r))}`)
      else if (e.isFile()) out.set(r, sha256(fs.readFileSync(path.join(ws, r))))
    }
  }
  walk('')
  return out
}

export const changedFiles = (a, b) => sortStrings(new Set([...a.keys(), ...b.keys()].filter(k => a.get(k) !== b.get(k))))

export function protectedInputs(ws, projects, fileTargets) {
  const rels = new Set(['package.json', 'pnpm-lock.yaml', 'pnpm-workspace.yaml', ...projects.map(p => (p === '.' ? 'package.json' : `${p}/package.json`)), ...fileTargets.map(t => t.packageJson)])
  const out = {}
  for (const rel of sortStrings(rels)) {
    const abs = path.join(ws, rel)
    out[rel] = fs.existsSync(abs) ? sha256(fs.readFileSync(abs)) : 'absent'
  }
  const cargo = []
  const walk = rel => {
    for (const e of fs.readdirSync(path.join(ws, rel), { withFileTypes: true })) {
      const r = rel ? `${rel}/${e.name}` : e.name
      if (e.name === 'node_modules' || e.name === '.git' || r === '.nx' || e.name === 'target') continue
      if (e.isDirectory()) walk(r)
      else if (e.name === 'Cargo.lock') cargo.push(r)
    }
  }
  walk('')
  for (const rel of cargo) out[rel] = sha256(fs.readFileSync(path.join(ws, rel)))
  return out
}

// --- generation steps (validation.md#generation-steps) ---

export const GENERATION_STEPS = [
  {
    id: 'cascade-generated',
    applies: ['cascade-compiler/package.json', 'ad-web-launcher/web-react/cascade.config.json'],
    commands: [
      ['pnpm', ['--filter', 'cascade', 'run', 'build']],
      ['pnpm', ['--filter', 'cascade', 'exec', 'node', 'dist/cli.js', 'build', '../ad-web-launcher/web-react']],
    ],
    writes: ['cascade-compiler/dist/', 'cascade-compiler/generated/'],
  },
]

function generationSteps() {
  // Test-only: a JSON list of steps replacing the built-in ones.
  if (process.env.DEPSTATE_TEST_GENERATION) return JSON.parse(process.env.DEPSTATE_TEST_GENERATION)
  return GENERATION_STEPS
}

export function runGeneration(ws, env, logs, inputs) {
  const results = []
  for (const step of generationSteps()) {
    if (!step.applies.every(rel => fs.existsSync(path.join(ws, rel)))) continue
    const before = snapshotFiles(ws)
    const inputsBefore = JSON.stringify(inputs())
    let ok = true
    let log = ''
    for (const [cmd, args] of step.commands) {
      const r = runIn(ws, env, cmd, args)
      log += `$ ${cmd} ${args.join(' ')}\n${r.output}\n`
      if (r.status !== 0) {
        ok = false
        break
      }
    }
    fs.writeFileSync(path.join(logs, `generate.${step.id}.log`), log)
    const changed = changedFiles(before, snapshotFiles(ws))
    const outside = changed.filter(f => !step.writes.some(w => f.startsWith(w)))
    const inputsChanged = inputsBefore !== JSON.stringify(inputs())
    const state = !ok ? 'failed' : outside.length || inputsChanged ? 'invalid' : 'ok'
    results.push({ id: step.id, state, wrote: changed.length, outside, inputsChanged })
    if (state !== 'ok') break
  }
  return results
}

// --- the boundary conditions (validation.md#the-isolation-boundary) ---

function walkLinks(ws) {
  const links = []
  const walk = rel => {
    for (const e of fs.readdirSync(path.join(ws, rel), { withFileTypes: true })) {
      const r = rel ? `${rel}/${e.name}` : e.name
      if (e.isSymbolicLink()) links.push(r)
      else if (e.isDirectory()) walk(r)
    }
  }
  walk('')
  return links
}

export function verifyBoundary({ ws, env, files, projects, nodeReal, nxMode }) {
  const conditions = {}
  const fail = (c, why) => conditions[c].problems.push(why)

  // 1. Correspondence.
  conditions.correspondence = { problems: [] }
  for (const [rel, content] of files) {
    const abs = path.join(ws, rel)
    if (!fs.existsSync(abs) || sha256(fs.readFileSync(abs)) !== sha256(content)) fail('correspondence', `${rel} differs from the state`)
  }
  const sync = runIn(ws, env, 'pnpm', ['install', '--frozen-lockfile', '--lockfile-only', '--offline'])
  if (sync.status !== 0) {
    const retry = sync.output.includes('ERR_PNPM_NO_OFFLINE_META') ? runIn(ws, env, 'pnpm', ['install', '--frozen-lockfile', '--lockfile-only']) : sync
    if (retry.status !== 0) fail('correspondence', `sync check failed: ${retry.output.trim().split('\n').slice(-2).join(' | ')}`)
  }
  const listRes = runIn(ws, env, 'pnpm', ['list', '-r', '--lockfile-only', '--json', '--depth', 'Infinity'])
  if (listRes.status !== 0) fail('correspondence', 'pnpm list --lockfile-only failed')
  else {
    const expected = expectedStoreDirs(JSON.parse(listRes.output.slice(listRes.output.indexOf('['))), ws)
    const modules = readModulesYaml(path.join(ws, 'node_modules', '.modules.yaml'))
    const skipped = new Set(modules.skipped.map(stripPeerSuffix))
    const storeAbs = path.join(ws, 'node_modules', '.pnpm')
    const installed = new Set(fs.readdirSync(storeAbs, { withFileTypes: true }).filter(e => e.isDirectory() && e.name !== 'node_modules').map(e => e.name))
    const extra = [...installed].filter(d => !expected.has(d))
    const missing = [...expected].filter(([d, ref]) => !installed.has(d) && !skipped.has(ref)).map(([d]) => d)
    if (extra.length) fail('correspondence', `store directories beyond the lockfile: ${extra.slice(0, 5).join(', ')}${extra.length > 5 ? ` (+${extra.length - 5})` : ''}`)
    if (missing.length) fail('correspondence', `store directories missing: ${missing.slice(0, 5).join(', ')}`)
    conditions.correspondence.storeDirs = installed.size
    conditions.correspondence.skippedOptional = [...expected.values()].filter(ref => skipped.has(ref)).length
  }
  const links = walkLinks(ws)
  for (const rel of links) {
    let real
    try {
      real = fs.realpathSync(path.join(ws, rel))
    } catch {
      fail('correspondence', `dangling symlink ${rel}`)
      continue
    }
    if (!isInside(real, ws)) fail('correspondence', `symlink ${rel} resolves outside the workspace (${real})`)
  }
  conditions.correspondence.links = links.length
  for (const name of pnpmSkillLinkNames(ws)) {
    const abs = path.join(ws, '.claude', 'skills', name)
    if (!fs.lstatSync(abs, { throwIfNoEntry: false })?.isSymbolicLink() || !fs.existsSync(abs)) fail('correspondence', `skill link ${name} missing or broken`)
  }

  // 2. Nothing resolves from outside.
  conditions.noEscape = { problems: [] }
  for (let d = path.dirname(ws); ; d = path.dirname(d)) {
    if (fs.existsSync(path.join(d, 'node_modules'))) fail('noEscape', `node_modules above the workspace: ${path.join(d, 'node_modules')}`)
    if (d === path.dirname(d)) break
  }
  for (const g of [path.join(env.HOME, '.node_modules'), path.join(env.HOME, '.node_libraries'), path.join(path.dirname(path.dirname(nodeReal)), 'lib', 'node')]) {
    if (fs.existsSync(g)) fail('noEscape', `Node global folder exists: ${g}`)
  }
  const allowed = new Set(['HOME', 'LANG', 'TERM', 'PATH', 'PNPM_CONFIG_STORE_DIR', 'PNPM_CONFIG_MINIMUM_RELEASE_AGE_STRICT', 'PNPM_CONFIG_VERIFY_DEPS_BEFORE_RUN', 'NX_WORKSPACE_ROOT_PATH', 'NX_DAEMON', 'NX_NO_CLOUD', 'NX_SKIP_NX_CACHE', ...passthrough()])
  const seen = runIn(ws, env, 'node', ['-e', 'console.log(JSON.stringify(Object.keys(process.env)))'])
  const stray = JSON.parse(seen.output.trim()).filter(k => !allowed.has(k))
  if (stray.length) fail('noEscape', `unexpected environment variables: ${stray.join(', ')}`)
  conditions.noEscape.environment = JSON.parse(seen.output.trim()).sort()

  // 3. Nx acts on the copy.
  conditions.nx = { problems: [], applicable: nxMode }
  if (nxMode) {
    const res = runIn(ws, env, './nx', ['show', 'projects', '--json'])
    let names = []
    try {
      names = JSON.parse(res.output.slice(res.output.indexOf('[')))
    } catch {
      fail('nx', `nx show projects failed: ${res.output.trim().split('\n').slice(-2).join(' | ')}`)
    }
    for (const name of names) {
      const r = runIn(ws, env, './nx', ['show', 'project', name, '--json'])
      let root = null
      try {
        root = JSON.parse(r.output.slice(r.output.indexOf('{'))).root
      } catch {}
      if (root === null || !fs.existsSync(path.join(ws, root))) fail('nx', `project ${name}: root ${root} not inside the workspace`)
    }
    if (!fs.existsSync(path.join(ws, '.nx', 'workspace-data'))) fail('nx', "Nx didn't write its state inside the workspace")
    conditions.nx.projects = names.length
  }

  for (const c of Object.values(conditions)) c.ok = c.problems.length === 0
  return conditions
}

// --- the target matrix (validation.md#which-targets) ---

const RUN_ORDER = ['type', 'test', 'oxlint', 'eslint', 'stylelint', 'lint', 'knip', 'build']

// Workspace projects in dependency order: every project after the workspace projects it depends
// on (through `workspace:` specifiers), ties broken by path. A dependent's targets can import a
// workspace dependency's build output (git-ignored, such as dasx's dist/), so that dependency's
// targets, its build included, must run first. Projects in a cycle follow, by path.
export function dependencyOrder(ws, projects) {
  const manifests = new Map(projects.filter(r => r !== '.').map(rel => [rel, JSON.parse(fs.readFileSync(path.join(ws, rel, 'package.json'), 'utf8'))]))
  const relByName = new Map([...manifests].filter(([, m]) => m.name).map(([rel, m]) => [m.name, rel]))
  const deps = new Map()
  for (const [rel, m] of manifests) {
    const names = ['dependencies', 'devDependencies', 'optionalDependencies'].flatMap(f => Object.entries(m[f] ?? {}).filter(([, spec]) => String(spec).startsWith('workspace:')).map(([n]) => n))
    deps.set(rel, new Set(names.map(n => relByName.get(n)).filter(r => r && r !== rel)))
  }
  const order = []
  const done = new Set()
  while (order.length < deps.size) {
    const ready = sortStrings([...deps.keys()].filter(r => !done.has(r) && [...deps.get(r)].every(d => done.has(d))))
    if (ready.length === 0) {
      order.push(...sortStrings([...deps.keys()].filter(r => !done.has(r))))
      break
    }
    order.push(ready[0])
    done.add(ready[0])
  }
  return { order, manifests }
}

export function buildMatrix(ws, projects) {
  const matrix = []
  const { order, manifests } = dependencyOrder(ws, projects)
  for (const rel of order) {
    const manifest = manifests.get(rel)
    if (!manifest.name) continue
    const s = manifest.scripts || {}
    const lints = ['oxlint', 'eslint', 'stylelint'].filter(k => s[k])
    for (const target of RUN_ORDER) {
      if (!s[target]) continue
      if (target === 'lint' && lints.length) continue
      matrix.push({ project: manifest.name, rel, target })
    }
  }
  return matrix
}

// Lines that identify a failure, with paths, timings and colours removed, so that "the same
// failure" can be told from "a different failure". Stack frames inside node_modules are dropped:
// they describe a tool's internals (versioned store paths, hashed chunk names), which change
// whenever that tool is updated, while the failure itself doesn't (found in the stage 7a preflight:
// rolldown 1.3.4 -> 1.4.0 changed only the frames of an unchanged vitest config error). Versioned
// store directories left in other lines are normalised the same way.
const STACK_FRAME = /^(at |❯ )/
export function failureSignature(output, ws) {
  const lines = output
    .replace(/\x1b\[[0-9;]*m/g, '')
    .split('\n')
    .map(l => l.split(ws).join('<WS>').replace(/\(?\d+(\.\d+)?\s?m?s\)?/g, '').replace(/\s+/g, ' ').trim())
    .filter(l => !(STACK_FRAME.test(l) && l.includes('node_modules/')))
    .map(l => l.replace(/node_modules\/\.pnpm\/((?:@[^+/]+\+)?[^@/]+)@[^/]+/g, 'node_modules/.pnpm/$1@*'))
    .filter(l => /error|ERR_|✕|×|FAIL|Cannot|failed|Unused|Unlisted|AssertionError|not assignable|No test files/i.test(l))
    .filter(l => !/Run duration|Critical path|Recoverable time|Failed tasks|Hint:|Running target/.test(l))
  const unique = sortStrings(new Set(lines))
  return { hash: sha256(unique.join('\n')).slice(0, 16), lines: unique.slice(0, 12) }
}

export function runTarget({ ws, env, logs, item, nxMode, inputs }) {
  const before = JSON.stringify(inputs())
  const r = nxMode
    ? runIn(ws, env, './nx', ['run', `${item.project}:${item.target}`, '--skip-nx-cache', '--output-style=static'])
    : runIn(ws, env, 'pnpm', ['--filter', `./${item.rel}`, 'run', item.target])
  const changed = before !== JSON.stringify(inputs())
  fs.writeFileSync(path.join(logs, `${item.project}.${item.target}.log`), r.output)
  let outcome
  if (changed) outcome = 'invalid'
  else if (r.timedOut) outcome = 'fail'
  else if (item.target === 'test' && /No test files found/.test(r.output)) outcome = 'no-coverage'
  else if (r.status === 0) outcome = 'pass'
  else outcome = 'fail'
  const result = { ...item, outcome, exit: r.status, durationMs: r.durationMs }
  if (r.timedOut) result.timedOut = true
  if (outcome === 'fail' || outcome === 'no-coverage') result.signature = failureSignature(r.output, ws)
  if (changed) result.inputsChanged = true
  return result
}

export function writeResults(file, results) {
  atomicWriteJson(file, results)
}

export function rehearse(ws, env) {
  const r = runIn(ws, env, 'pnpm', ['install', '--frozen-lockfile'])
  let cause = null
  if (r.status !== 0) {
    if (r.output.includes('ERR_PNPM_IGNORED_BUILDS')) cause = 'build-approval'
    else if (r.output.includes('ERR_PNPM_OUTDATED_LOCKFILE')) cause = 'lockfile-not-frozen'
    else if (/ERR_PNPM_(FETCH|META_FETCH|NO_OFFLINE)/.test(r.output)) cause = 'network-or-store'
    else cause = 'other'
  }
  return { exit: r.status, cause, output: r.output, durationMs: r.durationMs }
}

export function checkPnpmInEnv(ws, env) {
  const r = runIn(ws, env, 'pnpm', ['--version'])
  if (r.output.trim() !== VERIFIED_PNPM_VERSION) throw refused(`pnpm in the validation environment is ${r.output.trim()}, not ${VERIFIED_PNPM_VERSION}`)
}

export { pnpmBinary }
