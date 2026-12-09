// Capturing the baseline and comparing a workspace against it
// (references/rollback.md#the-baseline). Comparisons use content hashes and link text only.

import fs from 'node:fs'
import path from 'node:path'
import { conflict } from './errors.mjs'
import { gitStateOf, gitStatus, ignoredAmong, trackedFiles } from './git.mjs'
import { compareInstalled, snapshotInstalled } from './installed.mjs'
import { scanManifests } from './inventory.mjs'
import { isInside } from './paths.mjs'
import { describePath, sameDescription, sha256, sortStrings } from './util.mjs'

const DEP_TYPES = ['dependencies', 'devDependencies', 'optionalDependencies']
const DEP_FIELDS = ['dependencies', 'devDependencies', 'optionalDependencies', 'peerDependencies']

const manifestPath = rel => (rel === '.' ? 'package.json' : `${rel}/package.json`)

// Describes a path, keeping the file's bytes so the baseline copy is exactly what was hashed.
function describeWithContent(root, rel) {
  const abs = path.join(root, rel)
  const desc = describePath(abs)
  if (desc.type !== 'file') return { desc }
  const content = fs.readFileSync(abs)
  return { desc: { ...desc, sha256: sha256(content), size: content.length }, content }
}

export const dependencyFieldsOf = manifest => Object.fromEntries(DEP_FIELDS.map(f => [f, manifest?.[f] ?? {}]))

// Every `file:` dependency of the workspace manifests, with its target's package.json.
export function findFileTargets(root, projectRels) {
  const targets = []
  for (const rel of projectRels) {
    const manifest = JSON.parse(fs.readFileSync(path.join(root, manifestPath(rel)), 'utf8'))
    for (const type of DEP_TYPES) {
      for (const [name, spec] of Object.entries(manifest[type] || {})) {
        if (typeof spec !== 'string' || !spec.startsWith('file:')) continue
        const dir = path.normalize(path.join(rel, spec.slice('file:'.length)))
        if (path.isAbsolute(dir) || !isInside(path.join(root, dir), root)) {
          throw conflict(`${manifestPath(rel)}: ${name} -> ${spec} points outside the workspace`)
        }
        targets.push({ manifest: manifestPath(rel), dependency: name, type, specifier: spec, dir, packageJson: `${dir}/package.json` })
      }
    }
  }
  return targets
}

function readDependencyFields(root, rel) {
  try {
    return dependencyFieldsOf(JSON.parse(fs.readFileSync(path.join(root, rel), 'utf8')))
  } catch {
    return null
  }
}

function workflowFiles(root) {
  const dir = path.join(root, '.github', 'workflows')
  if (!fs.existsSync(dir)) return []
  return sortStrings(fs.readdirSync(dir).filter(n => /\.ya?ml$/.test(n)).map(n => `.github/workflows/${n}`))
}

// Captures everything the baseline records. Returns { record, copies } where copies maps
// workspace-relative paths to the exact bytes that were hashed.
export function captureBaseline(root, { inventory, projectRels }) {
  const copies = new Map()
  const status = gitStatus(root)
  const statusByPath = new Map(status.entries.map(e => [e.path, e]))
  const tracked = trackedFiles(root)

  const fileTargets = findFileTargets(root, projectRels)
  const installed = snapshotInstalled(root, projectRels.filter(r => r !== '.'))

  const depPaths = sortStrings(new Set([
    ...projectRels.map(manifestPath),
    'pnpm-lock.yaml',
    'pnpm-workspace.yaml',
    '.npmrc',
    ...fileTargets.map(t => t.packageJson),
    ...(installed.present ? installed.skillLinks.map(e => e.path) : []),
  ]))
  const ignored = ignoredAmong(root, depPaths.filter(p => fs.existsSync(path.join(root, p))))
  const dependencyFiles = {}
  for (const rel of depPaths) {
    const { desc, content } = describeWithContent(root, rel)
    if (content) copies.set(rel, content)
    dependencyFiles[rel] = { ...desc, git: gitStateOf(rel, { statusByPath, tracked, ignored, exists: desc.type !== 'absent' }) }
  }

  const missingTargets = fileTargets.filter(t => dependencyFiles[t.packageJson].type !== 'file')
  if (missingTargets.length) {
    throw conflict(`file: dependency target missing: ${missingTargets.map(t => `${t.manifest} ${t.dependency} -> ${t.packageJson}`).join('; ')}`)
  }
  for (const t of fileTargets) t.dependencyFields = readDependencyFields(root, t.packageJson)

  const watched = {}
  for (const rel of [...workflowFiles(root), ...inventory.outside.map(manifestPath)]) {
    if (rel in dependencyFiles) continue // a file: target's manifest is a dependency file, not just watched
    watched[rel] = describePath(path.join(root, rel))
  }

  const dirty = {}
  for (const e of status.entries) {
    dirty[e.path] = { xy: e.xy, ...(e.orig ? { orig: e.orig } : {}), state: describePath(path.join(root, e.path)) }
  }

  const record = {
    dependencyFiles,
    fileTargets,
    watched,
    manifestsScan: inventory.C,
    dirty,
    gitStatus: status.entries,
    installed,
  }
  return { record, copies }
}

const under = (p, prefix) => p === prefix || p.startsWith(`${prefix.replace(/\/+$/, '')}/`)

// Compares the live workspace with a baseline record. Returns { differences, acknowledged }.
// expected: the owned state to compare against instead of the baseline, after applied groups:
//   { files: Map(rel -> sha256 | null for absent), installed: snapshot }
// ignoreStoreDirs: store directories the run itself orphaned (a restore leaves them behind).
export function compareWithBaseline(root, baseline, { acks = [], projectRels, expected = null, ignoreStoreDirs = [] }) {
  const diffs = []
  const add = d => diffs.push(d)
  const isDependencyPath = rel => rel in baseline.dependencyFiles

  for (const [rel, rec] of Object.entries(baseline.dependencyFiles)) {
    const now = describePath(path.join(root, rel))
    if (expected?.files?.has(rel)) {
      const want = expected.files.get(rel)
      const ok = want === null ? now.type === 'absent' : now.type === 'file' && now.sha256 === want
      if (!ok) add({ kind: 'dependency-file', path: rel, from: want === null ? 'absent' : `file sha256:${want.slice(0, 12)}`, to: summarise(now) })
    } else if (!sameDescription(rec, now)) {
      add({ kind: 'dependency-file', path: rel, from: summarise(rec), to: summarise(now) })
    }
  }

  for (const t of baseline.fileTargets) {
    const fieldsNow = readDependencyFields(root, t.packageJson)
    if (JSON.stringify(fieldsNow) !== JSON.stringify(t.dependencyFields)) {
      add({ kind: 'file-target', path: t.packageJson, detail: fieldsNow ? 'dependency fields changed (pnpm will consider the lockfile out of date)' : 'target package.json missing or unreadable' })
    }
  }

  const watchedNow = new Set(workflowFiles(root))
  for (const [rel, rec] of Object.entries(baseline.watched)) {
    const now = describePath(path.join(root, rel))
    if (!sameDescription(rec, now)) add({ kind: 'watched', path: rel, from: summarise(rec), to: summarise(now) })
    watchedNow.delete(rel)
  }
  for (const rel of watchedNow) add({ kind: 'watched', path: rel, from: 'absent', to: 'created' })

  const scanNow = scanManifests(root)
  for (const rel of scanNow.filter(d => !baseline.manifestsScan.includes(d))) add({ kind: 'manifest-inventory', path: manifestPath(rel), from: 'absent', to: 'created' })
  for (const rel of baseline.manifestsScan.filter(d => !scanNow.includes(d))) add({ kind: 'manifest-inventory', path: manifestPath(rel), from: 'present', to: 'absent' })

  const statusNow = gitStatus(root)
  const reported = new Set(diffs.map(d => d.path))
  for (const [rel, rec] of Object.entries(baseline.dirty)) {
    const now = describePath(path.join(root, rel))
    if (isDependencyPath(rel)) continue // judged by content above
    if (!sameDescription(rec.state, now) && !reported.has(rel)) {
      add({ kind: 'pre-existing-dirty', path: rel, from: summarise(rec.state), to: summarise(now) })
      reported.add(rel)
    }
  }
  const nowByPath = new Map(statusNow.entries.map(e => [e.path, e]))
  for (const e of statusNow.entries) {
    if (baseline.dirty[e.path] || reported.has(e.path) || isDependencyPath(e.path)) continue
    add({ kind: 'new-change', path: e.path, detail: `git status ${e.xy} (clean at baseline)` })
  }
  for (const [rel, rec] of Object.entries(baseline.dirty)) {
    const now = nowByPath.get(rel)
    if (!now && !reported.has(rel) && !isDependencyPath(rel)) add({ kind: 'git-state', path: rel, detail: `was ${rec.xy} at baseline, no longer in git status (committed, staged away or reverted)` })
  }

  // Skill links are dependency files and were compared above; report each change once.
  const orphans = new Set(ignoreStoreDirs.map(d => `node_modules/.pnpm/${d}`))
  for (const d of compareInstalled(expected?.installed ?? baseline.installed, snapshotInstalled(root, projectRels.filter(r => r !== '.')))) {
    if (d.area === 'skillLinks') continue
    if (d.area === 'storeDirs' && d.from === 'absent' && orphans.has(d.path)) continue
    add({ kind: 'installed', ...d })
  }

  const differences = []
  const acknowledged = []
  for (const d of diffs) {
    const ack = acks.find(a => under(d.path, a.path))
    if (ack && d.kind !== 'dependency-file' && d.kind !== 'file-target') acknowledged.push({ ...d, ack: ack.path })
    else differences.push(d)
  }
  return { differences, acknowledged }
}

function summarise(desc) {
  if (!desc) return 'unknown'
  if (desc.type === 'file') return `file sha256:${desc.sha256.slice(0, 12)}`
  if (desc.type === 'symlink') return `symlink -> ${desc.target}${desc.resolves ? '' : ' (dangling)'}`
  return desc.type
}
