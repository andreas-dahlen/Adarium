// Semantic diff between two dependency states (references/helper.md#semantic-diff).
// A state is the `pnpm list -r --lockfile-only --json --depth Infinity` output for a workspace
// plus its manifests. No lockfile parsing: tree position tells direct from transitive, and the
// store path (e.g. react-dom@18.3.1_react@18.3.1) carries the peer resolution (pnpm-behaviour.md Q24).

import path from 'node:path'
import { canonicalJson, sortStrings } from './util.mjs'

const DEP_TYPES = ['dependencies', 'devDependencies', 'optionalDependencies']
const DECLARED = ['dependencies', 'devDependencies', 'optionalDependencies', 'peerDependencies']
export const TOOLCHAIN = new Set(['typescript', 'vite', 'vitest', 'eslint', 'oxlint', '@types/node'])

const isLocal = version => typeof version !== 'string' || version.startsWith('link:') || version.startsWith('file:')

// state: { list, manifests: Map(projectRel -> manifest object), root }
export function indexState({ list, manifests, root }) {
  const storePrefix = `${path.join(root, 'node_modules', '.pnpm')}${path.sep}`
  const dirOf = p => (typeof p === 'string' && p.startsWith(storePrefix) ? p.slice(storePrefix.length).split(path.sep)[0] : null)
  const packages = new Map()
  const addPackage = (name, node) => {
    if (!node || isLocal(node.version)) return
    if (!packages.has(name)) packages.set(name, new Map())
    const versions = packages.get(name)
    if (!versions.has(node.version)) versions.set(node.version, new Set())
    const dir = dirOf(node.path)
    if (dir) versions.get(node.version).add(dir)
  }
  const walk = deps => {
    for (const [name, node] of Object.entries(deps || {})) {
      addPackage(name, node)
      if (node && !node.deduped && !String(node.version).startsWith('link:')) walk(node.dependencies)
    }
  }
  const projects = new Map()
  const directNames = new Set()
  for (const project of list) {
    const rel = path.relative(root, project.path) || '.'
    const direct = {}
    for (const type of DEP_TYPES) {
      direct[type] = {}
      for (const [name, node] of Object.entries(project[type] || {})) {
        direct[type][name] = { version: node.version, dir: dirOf(node.path), specifier: manifests.get(rel)?.[type]?.[name] ?? null }
        directNames.add(name)
      }
      walk(project[type])
    }
    projects.set(rel, { name: project.name ?? null, direct, manifest: manifests.get(rel) ?? null })
  }
  return { projects, packages, directNames }
}

const versionsOf = (index, name) => sortStrings(index.packages.get(name)?.keys() ?? [])

export function semanticDiff(before, after) {
  const direct = []
  for (const rel of sortStrings(new Set([...before.projects.keys(), ...after.projects.keys()]))) {
    const b = before.projects.get(rel)?.direct ?? {}
    const a = after.projects.get(rel)?.direct ?? {}
    for (const type of DEP_TYPES) {
      for (const name of sortStrings(new Set([...Object.keys(b[type] || {}), ...Object.keys(a[type] || {})]))) {
        const from = b[type]?.[name] ?? null
        const to = a[type]?.[name] ?? null
        let change = null
        if (!from) change = 'added'
        else if (!to) change = 'removed'
        else if (from.version !== to.version || from.specifier !== to.specifier) change = 'changed'
        else if (from.dir !== to.dir) change = 'peer-resolution'
        if (change) direct.push({ project: rel, type, name, change, from, to })
      }
    }
  }
  const directNames = new Set([...before.directNames, ...after.directNames])
  const transitive = []
  for (const name of sortStrings(new Set([...before.packages.keys(), ...after.packages.keys()]))) {
    if (directNames.has(name)) continue
    const from = versionsOf(before, name)
    const to = versionsOf(after, name)
    if (canonicalJson(from) !== canonicalJson(to)) transitive.push({ name, from, to })
  }
  const packagesAdded = sortStrings([...after.packages.keys()].filter(n => !before.packages.has(n)))
  const packagesRemoved = sortStrings([...before.packages.keys()].filter(n => !after.packages.has(n)))
  return { direct, transitive, packagesAdded, packagesRemoved }
}

// Adds compatibility flags. getMeta(name, version) returns registry metadata, or null when
// metadata isn't available; flags that need it are then listed as unevaluated, never as clear.
export function addFlags(diff, before, after, getMeta) {
  const meta = (name, version) => (version && !isLocal(version) ? getMeta(name, version) : undefined)
  const compare = (item, name, oldVersion, newVersion, declaredByProject) => {
    const flags = []
    const unevaluated = []
    if (TOOLCHAIN.has(name)) flags.push('toolchain')
    if (!before.packages.has(name) && after.packages.has(name)) flags.push('new-package')
    if (before.packages.has(name) && !after.packages.has(name)) flags.push('removed-package')
    const next = meta(name, newVersion)
    const prev = oldVersion ? meta(name, oldVersion) : undefined
    if (newVersion && !isLocal(newVersion)) {
      if (next === null || (oldVersion && prev === null)) {
        unevaluated.push('peer-range-change', 'engines-changed', 'deprecated', ...(declaredByProject ? ['auto-installed-peer'] : []))
      } else if (next) {
        if (prev && canonicalJson(prev.peerDependencies ?? {}) !== canonicalJson(next.peerDependencies ?? {})) flags.push('peer-range-change')
        if (prev && canonicalJson(prev.engines ?? {}) !== canonicalJson(next.engines ?? {})) flags.push('engines-changed')
        if (next.deprecated) flags.push(`deprecated: ${next.deprecated}`)
        if (declaredByProject) {
          // Only a peer the change newly requires counts: one the old version already required
          // was already auto-installed at the base (a baseline condition, not a change).
          const required = m => new Set(Object.keys(m?.peerDependencies ?? {}).filter(p => !m?.peerDependenciesMeta?.[p]?.optional))
          const before = prev ? required(prev) : new Set()
          for (const peer of sortStrings(required(next))) {
            if (!declaredByProject.has(peer) && !before.has(peer)) flags.push(`auto-installed-peer: ${peer}`)
          }
        }
      }
    }
    item.flags = flags
    if (unevaluated.length) item.unevaluated = unevaluated
  }
  for (const item of diff.direct) {
    if (item.change === 'removed') {
      compare(item, item.name, null, null, null)
      continue
    }
    if (item.change === 'peer-resolution') {
      // Same version and specifier; only the peer it resolved to moved (its store path changed).
      item.flags = []
      continue
    }
    const manifest = after.projects.get(item.project)?.manifest ?? {}
    const declared = new Set(DECLARED.flatMap(f => Object.keys(manifest[f] ?? {})))
    compare(item, item.name, item.from?.version ?? null, item.to.version, declared)
  }
  for (const item of diff.transitive) {
    const added = item.to.filter(v => !item.from.includes(v))
    const removed = item.from.filter(v => !item.to.includes(v))
    compare(item, item.name, removed.at(-1) ?? null, added.at(-1) ?? null, null)
  }
  return diff
}

export function formatDiff(diff) {
  const lines = []
  const ver = e => (e ? `${e.version}${e.specifier ? ` (${e.specifier})` : ''}` : '-')
  const fl = item => [...(item.flags ?? []), ...(item.unevaluated ?? []).map(u => `${u}?`)].join(', ')
  const versionChanges = diff.direct.filter(d => d.change !== 'peer-resolution')
  const peerOnly = diff.direct.filter(d => d.change === 'peer-resolution')
  lines.push(`Direct changes: ${versionChanges.length}`)
  for (const d of versionChanges) lines.push(`  ${d.project} ${d.type} ${d.name}: ${ver(d.from)} -> ${ver(d.to)} [${d.change}]${fl(d) ? ` {${fl(d)}}` : ''}`)
  lines.push(`Peer resolution only (same version, a peer moved): ${peerOnly.length}`)
  for (const d of peerOnly) lines.push(`  ${d.project} ${d.name}@${d.to.version}: ${d.from.dir} -> ${d.to.dir}`)
  lines.push(`Transitive changes: ${diff.transitive.length}`)
  for (const t of diff.transitive) lines.push(`  ${t.name}: ${t.from.join(', ') || '-'} -> ${t.to.join(', ') || '-'}${fl(t) ? ` {${fl(t)}}` : ''}`)
  lines.push(`Packages added: ${diff.packagesAdded.join(', ') || 'none'}`)
  lines.push(`Packages removed: ${diff.packagesRemoved.join(', ') || 'none'}`)
  lines.push('A flag ending in ? was not evaluated (no registry metadata).')
  return lines.join('\n')
}
