// Previews (references/helper.md#previews-and-approvals): pnpm resolves one group in a disposable
// copy of its base state, inside the run directory. Nothing here runs in the workspace.

import fs from 'node:fs'
import path from 'node:path'
import { refused, usageError } from './errors.mjs'
import { addFlags, indexState, semanticDiff } from './listdiff.mjs'
import { isInside } from './paths.mjs'
import { pnpmBinary } from './pnpm.mjs'
import { atomicWrite, atomicWriteJson, canonicalJson, run, sha256, sortStrings } from './util.mjs'

// The environment every pnpm command in a preview copy uses, identically (SKILL.md#command-environment).
export function previewEnv(base = process.env) {
  const env = { ...base, PNPM_CONFIG_MINIMUM_RELEASE_AGE_STRICT: 'true' }
  delete env.npm_config_minimum_release_age_strict
  return env
}

const NAME = /^(?:@[a-z0-9][\w.-]*\/)?[a-z0-9*][\w.*-]*$/i
const EXACT = /^\d+\.\d+\.\d+(?:-[0-9A-Za-z.-]+)?(?:\+[0-9A-Za-z.-]+)?$/

// Validates a spec file's content. Returns the normalised spec.
export function validateSpec(spec, { projects }) {
  if (!spec || typeof spec !== 'object') throw usageError('spec must be a JSON object')
  if (spec.kind === 'refresh') {
    const exclude = spec.exclude ?? []
    if (!Array.isArray(exclude) || exclude.some(n => typeof n !== 'string' || !NAME.test(n))) throw usageError('refresh spec: exclude must be a list of package names or name globs')
    return { kind: 'refresh', exclude: sortStrings(new Set(exclude)) }
  }
  if (spec.kind === 'set') {
    if (!Array.isArray(spec.changes) || spec.changes.length === 0) throw usageError('set spec: changes must be a non-empty list')
    const changes = spec.changes.map(c => {
      if (!projects.includes(c?.project)) throw usageError(`set spec: unknown project ${JSON.stringify(c?.project)} (projects: ${projects.join(', ')})`)
      if (typeof c.package !== 'string' || !NAME.test(c.package) || c.package.includes('*')) throw usageError(`set spec: invalid package ${JSON.stringify(c.package)}`)
      if (typeof c.version !== 'string' || !EXACT.test(c.version)) throw usageError(`set spec: ${c.package}: version must be exact (x.y.z), got ${JSON.stringify(c.version)}`)
      return { project: c.project, package: c.package, version: c.version }
    })
    return { kind: 'set', changes: changes.sort((a, b) => canonicalJson(a) < canonicalJson(b) ? -1 : 1) }
  }
  throw usageError(`spec kind must be "refresh" or "set", got ${JSON.stringify(spec.kind)}`)
}

// The pnpm commands a spec runs, in order.
export function commandsFor(spec) {
  if (spec.kind === 'refresh') return [['update', '-r', '--lockfile-only', ...spec.exclude.map(n => `!${n}`)]]
  const byProject = new Map()
  for (const c of spec.changes) {
    if (!byProject.has(c.project)) byProject.set(c.project, [])
    byProject.get(c.project).push(`${c.package}@${c.version}`)
  }
  return [...byProject].map(([project, pkgs]) => ['--filter', project === '.' ? '.' : `./${project}`, 'update', ...pkgs, '--lockfile-only'])
}

function filesOf(dir) {
  const out = new Map()
  const walk = rel => {
    for (const e of fs.readdirSync(path.join(dir, rel), { withFileTypes: true })) {
      const r = rel ? `${rel}/${e.name}` : e.name
      if (e.isDirectory()) walk(r)
      else if (e.isFile()) out.set(r, sha256(fs.readFileSync(path.join(dir, r))))
      else out.set(r, `symlink:${fs.readlinkSync(path.join(dir, r))}`)
    }
  }
  walk('')
  return out
}

// ERR_PNPM_PEER_DEP_ISSUES output -> [{ project, peer, installed, wantedBy: ['pkg@ver'] }]
export function parsePeerConflicts(output) {
  const conflicts = []
  let project = null
  let current = null
  for (const raw of output.replace(/\x1b\[[0-9;]*m/g, '').split('\n')) {
    const line = raw.replace(/\s+$/, '')
    if (/^[^\s✕✗]/.test(line) && !/^(hint|\[ERR|Error|  )/.test(line) && !line.includes(':')) project = line.trim()
    const unmet = /^\s+[✕✗] (?:unmet|missing) peer (\S+)/.exec(line)
    if (unmet) {
      current = { project, peer: unmet[1], installed: null, wantedBy: [] }
      conflicts.push(current)
      continue
    }
    if (!current) continue
    const inst = /^\s+Installed: (\S+)/.exec(line)
    if (inst) current.installed = inst[1]
    const by = /^\s{6,}((?:@[^@\s/]+\/)?[^@\s/]+)@(\S+)$/.exec(line)
    if (by) current.wantedBy.push(`${by[1]}@${by[2]}`)
  }
  return conflicts
}

const nameOf = ref => ref.slice(0, ref.lastIndexOf('@'))

// Classifies a preview from pnpm's exit and output and from which files changed.
export function classifyPreview({ exit, output, changed, allowed }) {
  const configWrites = changed.filter(f => f === 'pnpm-workspace.yaml' || f === 'package.json' || f === '.npmrc')
  if (configWrites.length) return { state: 'configuration-write', files: configWrites }
  const unexpected = changed.filter(f => !allowed.has(f))
  if (unexpected.length) return { state: 'other', why: 'pnpm changed files outside the lockfile and workspace manifests', files: unexpected }
  if (exit === 0) return { state: 'ok' }
  if (output.includes('ERR_PNPM_PEER_DEP_ISSUES')) {
    const conflicts = parsePeerConflicts(output)
    return { state: 'peer-conflict', conflicts, suggestExclude: sortStrings(new Set(conflicts.flatMap(c => c.wantedBy.map(nameOf)))) }
  }
  if (output.includes('ERR_PNPM_NO_MATURE_MATCHING_VERSION')) {
    const pkgs = sortStrings(new Set([...output.matchAll(/((?:@[\w.-]+\/)?[\w.-]+)@(\d+\.\d+\.\d+[\w.+-]*)/g)].map(m => `${m[1]}@${m[2]}`)))
    return { state: 'immature-version', packages: pkgs }
  }
  return { state: 'other', why: output.trim().split('\n').slice(-3).join(' | ') }
}

function pnpmIn(ws, args) {
  return run(pnpmBinary(), args, { cwd: ws, env: previewEnv() })
}

function listIn(ws) {
  const res = pnpmIn(ws, ['list', '-r', '--lockfile-only', '--json', '--depth', 'Infinity'])
  if (res.status !== 0) throw refused(`pnpm list in the preview copy failed (exit ${res.status}): ${res.stderr.trim()}`)
  return JSON.parse(res.stdout)
}

// Registry metadata for an exact version, queried from inside the preview copy. null if it fails,
// so the flags that need it are reported as unevaluated.
export function viewInPreview(ws, name, version) {
  const res = pnpmIn(ws, ['view', `${name}@${version}`, 'peerDependencies', 'peerDependenciesMeta', 'engines', 'deprecated', '--json'])
  if (res.status !== 0) return null
  const text = res.stdout.trim()
  try {
    return text === '' ? {} : JSON.parse(text)
  } catch {
    return null
  }
}

export function manifestsIn(ws, projects) {
  return new Map(projects.map(rel => [rel, JSON.parse(fs.readFileSync(path.join(ws, rel === '.' ? 'package.json' : `${rel}/package.json`), 'utf8'))]))
}

export const previewHashOf = ({ baseId, spec, files }) => sha256(canonicalJson({ base: baseId, spec, files }))

// Runs one preview attempt. attemptDir must not exist yet (attempts are never overwritten).
// baseFiles: Map(rel -> Buffer). Returns the preview record (also written as preview.json).
export function runPreview({ attemptDir, workspaceRoot, group, spec, base, baseFiles, projects, metadata = true, onWritten }) {
  if (isInside(attemptDir, workspaceRoot)) throw refused(`preview directory ${attemptDir} is inside the workspace; pnpm never resolves there`)
  fs.mkdirSync(attemptDir)
  const ws = path.join(attemptDir, 'ws')
  for (const [rel, content] of baseFiles) {
    const dest = path.join(ws, rel)
    fs.mkdirSync(path.dirname(dest), { recursive: true })
    atomicWrite(dest, content)
  }
  onWritten?.()
  const before = filesOf(ws)
  const baseList = listIn(ws)
  const commands = commandsFor(spec)
  let exit = 0
  let output = ''
  for (const args of commands) {
    const res = pnpmIn(ws, args)
    output += `$ pnpm ${args.join(' ')}\n${res.stdout}${res.stderr}\n`
    exit = res.status
    if (exit !== 0) break
  }
  fs.writeFileSync(path.join(attemptDir, 'pnpm.log'), output)
  const after = filesOf(ws)
  const changed = sortStrings(new Set([...before.keys(), ...after.keys()].filter(f => before.get(f) !== after.get(f))))
  const allowed = new Set(['pnpm-lock.yaml', ...projects.filter(p => p !== '.').map(p => `${p}/package.json`)])
  const outcome = classifyPreview({ exit, output, changed, allowed })
  const record = { group, spec, base, commands: commands.map(a => `pnpm ${a.join(' ')}`), exit, outcome, changed, createdAt: new Date().toISOString() }
  if (outcome.state === 'ok') {
    const files = Object.fromEntries([...after].sort(([a], [b]) => (a < b ? -1 : 1)))
    const resultList = listIn(ws)
    // The base manifests are the files written before pnpm ran, not the ones it rewrote.
    const baseManifests = new Map(projects.map(rel => [rel, JSON.parse(baseFiles.get(rel === '.' ? 'package.json' : `${rel}/package.json`).toString('utf8'))]))
    const b = indexState({ list: baseList, manifests: baseManifests, root: ws })
    const a = indexState({ list: resultList, manifests: manifestsIn(ws, projects), root: ws })
    const cache = new Map()
    const getMeta = (name, version) => {
      if (!metadata) return null
      const key = `${name}@${version}`
      if (!cache.has(key)) cache.set(key, viewInPreview(ws, name, version))
      return cache.get(key)
    }
    const diff = addFlags(semanticDiff(b, a), b, a, getMeta)
    if (spec.kind === 'refresh') flagExcludedReappearing(diff, b, a, spec.exclude)
    atomicWriteJson(path.join(attemptDir, 'base-list.json'), baseList)
    atomicWriteJson(path.join(attemptDir, 'list.json'), resultList)
    atomicWriteJson(path.join(attemptDir, 'diff.json'), diff)
    record.files = files
    record.previewHash = previewHashOf({ baseId: base.id, spec, files })
    record.summary = { direct: diff.direct.length, transitive: diff.transitive.length, packagesAdded: diff.packagesAdded, packagesRemoved: diff.packagesRemoved }
  }
  atomicWriteJson(path.join(attemptDir, 'preview.json'), record)
  return record
}

// Q20: excluding a name keeps its existing resolutions, but another update can still bring in a
// new version of it. Such items are flagged.
export function flagExcludedReappearing(diff, before, after, exclude) {
  const globs = exclude.map(e => new RegExp(`^${e.replace(/[.+^${}()|[\]\\]/g, '\\$&').replace(/\*/g, '.*')}$`))
  const excluded = name => globs.some(g => g.test(name))
  const newVersions = name => [...(after.packages.get(name)?.keys() ?? [])].filter(v => !before.packages.get(name)?.has(v))
  for (const item of [...diff.direct, ...diff.transitive]) {
    if (excluded(item.name) && newVersions(item.name).length) item.flags = [...(item.flags ?? []), 'excluded-name-reappears']
  }
  for (const name of [...after.packages.keys()].filter(excluded)) {
    const nv = newVersions(name)
    const listed = [...diff.direct, ...diff.transitive].some(i => i.name === name)
    if (nv.length && !listed) diff.transitive.push({ name, from: sortStrings(before.packages.get(name)?.keys() ?? []), to: sortStrings(after.packages.get(name).keys()), flags: ['excluded-name-reappears'] })
  }
  return diff
}
