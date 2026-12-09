// The installed state: links, store directories and leftovers
// (references/rollback.md#what-the-baseline-records). Recorded for reference and comparison;
// never restored by copying.

import fs from 'node:fs'
import path from 'node:path'
import { stripPeerSuffix } from './modules-yaml.mjs'
import { describePath, sortStrings } from './util.mjs'

// Names listed in the `# pnpm` block of .claude/skills/.gitignore: the pnpm-managed skill links.
export function pnpmSkillLinkNames(root) {
  const file = path.join(root, '.claude', 'skills', '.gitignore')
  if (!fs.existsSync(file)) return []
  const lines = fs.readFileSync(file, 'utf8').split('\n')
  const start = lines.indexOf('# pnpm')
  const end = lines.indexOf('# pnpm end')
  if (start === -1 || end === -1 || end < start) return []
  return lines.slice(start + 1, end).map(l => l.trim()).filter(l => l.startsWith('/')).map(l => l.slice(1))
}

// Lists the non-dot entries of a node_modules directory, expanding @scope directories.
function listEntries(root, relDir) {
  const abs = path.join(root, relDir)
  let names
  try {
    names = fs.readdirSync(abs)
  } catch {
    return []
  }
  const out = []
  for (const name of sortStrings(names)) {
    if (name.startsWith('.')) continue
    const rel = `${relDir}/${name}`
    const desc = describePath(path.join(root, rel))
    if (name.startsWith('@') && desc.type === 'dir') {
      for (const sub of sortStrings(fs.readdirSync(path.join(root, rel)))) {
        if (sub.startsWith('.')) continue
        out.push(entry(`${rel}/${sub}`, describePath(path.join(root, rel, sub))))
      }
    } else {
      out.push(entry(rel, desc))
    }
  }
  return out
}

function entry(rel, desc) {
  if (desc.type === 'symlink') return { path: rel, kind: 'link', target: desc.target, resolves: desc.resolves }
  return { path: rel, kind: desc.type }
}

export function snapshotInstalled(root, projectRels) {
  const storeAbs = path.join(root, 'node_modules', '.pnpm')
  if (!fs.existsSync(path.join(root, 'node_modules'))) return { present: false }
  const storeDirs = fs.existsSync(storeAbs)
    ? sortStrings(fs.readdirSync(storeAbs, { withFileTypes: true }).filter(e => e.isDirectory() && e.name !== 'node_modules').map(e => e.name))
    : []
  const entries = []
  const nestedStores = []
  for (const rel of sortStrings(new Set(['.', ...projectRels]))) {
    const nm = rel === '.' ? 'node_modules' : `${rel}/node_modules`
    entries.push(...listEntries(root, nm))
    if (rel !== '.') {
      const nested = path.join(root, nm, '.pnpm')
      if (describePath(nested).type === 'dir') nestedStores.push({ path: `${nm}/.pnpm`, entries: fs.readdirSync(nested).length })
    }
  }
  const hoisted = listEntries(root, 'node_modules/.pnpm/node_modules')
  const skillLinks = pnpmSkillLinkNames(root).map(name => entry(`.claude/skills/${name}`, describePath(path.join(root, '.claude', 'skills', name))))
  return { present: true, storeDirs, entries, hoisted, nestedStores, skillLinks }
}

// The store directories the lockfile implies, from `pnpm list --lockfile-only` output:
// dir -> name@version.
export function expectedStoreDirs(list, root) {
  const prefix = `${path.join(root, 'node_modules', '.pnpm')}${path.sep}`
  const expected = new Map()
  const walk = deps => {
    for (const [name, node] of Object.entries(deps || {})) {
      if (node && typeof node.path === 'string' && node.path.startsWith(prefix)) {
        expected.set(node.path.slice(prefix.length).split(path.sep)[0], `${name}@${node.version}`)
      }
      if (node && !node.deduped) walk(node.dependencies)
    }
  }
  for (const project of list) {
    walk(project.dependencies)
    walk(project.devDependencies)
    walk(project.optionalDependencies)
  }
  return expected
}

// Everything the installed state holds beyond (or short of) a clean install of the lockfile.
export function classifyLeftovers(snapshot, expected, skipped) {
  if (!snapshot.present) return null
  const skippedRefs = new Set(skipped.map(stripPeerSuffix))
  const installed = new Set(snapshot.storeDirs)
  const realEntries = snapshot.entries.filter(e => e.kind !== 'link').map(e => e.path)
  const danglingLinks = [...snapshot.entries, ...snapshot.hoisted, ...snapshot.skillLinks]
    .filter(e => e.kind === 'link' && !e.resolves)
    .map(e => e.path)
  const orphanStoreDirs = snapshot.storeDirs.filter(d => !expected.has(d))
  const missingStoreDirs = [...expected.entries()].filter(([d, ref]) => !installed.has(d) && !skippedRefs.has(ref)).map(([d]) => d)
  const skippedOptional = [...expected.entries()].filter(([d, ref]) => !installed.has(d) && skippedRefs.has(ref)).length
  return {
    realEntries: sortStrings(realEntries),
    danglingLinks: sortStrings(danglingLinks),
    orphanStoreDirs: sortStrings(orphanStoreDirs),
    nestedStores: snapshot.nestedStores,
    missingStoreDirs: sortStrings(missingStoreDirs),
    skippedOptional,
  }
}

// Compares two snapshots; returns differences as { path, from, to } items.
export function compareInstalled(before, after) {
  const diffs = []
  if (!before.present || !after.present) {
    if (before.present !== after.present) diffs.push({ path: 'node_modules', from: before.present ? 'present' : 'absent', to: after.present ? 'present' : 'absent' })
    return diffs
  }
  const key = e => `${e.kind}${e.kind === 'link' ? ` -> ${e.target}` : ''}`
  const mapOf = list => new Map(list.map(e => [e.path, key(e)]))
  for (const [name, b, a] of [
    ['entries', before.entries, after.entries],
    ['hoisted', before.hoisted, after.hoisted],
    ['skillLinks', before.skillLinks, after.skillLinks],
  ]) {
    const mb = mapOf(b)
    const ma = mapOf(a)
    for (const p of sortStrings(new Set([...mb.keys(), ...ma.keys()]))) {
      if (mb.get(p) !== ma.get(p)) diffs.push({ path: p, area: name, from: mb.get(p) ?? 'absent', to: ma.get(p) ?? 'absent' })
    }
  }
  const sb = new Set(before.storeDirs)
  const sa = new Set(after.storeDirs)
  for (const d of before.storeDirs) if (!sa.has(d)) diffs.push({ path: `node_modules/.pnpm/${d}`, area: 'storeDirs', from: 'dir', to: 'absent' })
  for (const d of after.storeDirs) if (!sb.has(d)) diffs.push({ path: `node_modules/.pnpm/${d}`, area: 'storeDirs', from: 'absent', to: 'dir' })
  const nb = new Map(before.nestedStores.map(n => [n.path, n.entries]))
  const na = new Map(after.nestedStores.map(n => [n.path, n.entries]))
  for (const p of sortStrings(new Set([...nb.keys(), ...na.keys()]))) {
    if (nb.get(p) !== na.get(p)) diffs.push({ path: p, area: 'nestedStores', from: nb.get(p) ?? 'absent', to: na.get(p) ?? 'absent' })
  }
  return diffs
}
