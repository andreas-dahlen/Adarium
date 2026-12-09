// The manifest inventory (references/rollback.md#manifest-inventory):
//   A: what pnpm considers the workspace (pnpm ls -r --depth -1 --json)
//   B: the helper's own expansion of pnpm-workspace.yaml's `packages:` patterns
//   C: a filesystem scan for package.json
// A and B must agree before anything else happens.

import fs from 'node:fs'
import path from 'node:path'
import { refused } from './errors.mjs'
import { sortStrings } from './util.mjs'

// A minimal reader for the one block it needs: a block-style `packages:` list of scalars.
// Anything else (flow style, nested structures, anchors) fails loudly instead of guessing.
export function readWorkspacePatterns(text) {
  const lines = text.split('\n')
  const start = lines.findIndex(l => /^packages:\s*(#.*)?$/.test(l))
  if (start === -1) {
    if (lines.some(l => /^packages:/.test(l))) throw refused('pnpm-workspace.yaml: `packages:` is not a block list; refusing to guess its structure')
    throw refused('pnpm-workspace.yaml has no `packages:` list')
  }
  const patterns = []
  for (const line of lines.slice(start + 1)) {
    if (line.trim() === '' || /^\s*#/.test(line)) continue
    if (/^\S/.test(line)) break
    // Unquoted scalars starting with YAML indicators (*, !, &, …) mean something else in YAML
    // (an alias, a tag, an anchor), so they're rejected rather than read as patterns.
    const m = /^\s+-\s+(?:'([^']*)'|"([^"]*)"|([^\s#'"&*!|>{[%@`][^#]*?))\s*(?:#.*)?$/.exec(line)
    // An unquoted `key: value` is a mapping, not a scalar pattern.
    if (!m || (m[3] !== undefined && /:(\s|$)/.test(m[3]))) {
      throw refused(`pnpm-workspace.yaml: unrecognised line in \`packages:\`: ${JSON.stringify(line)}`)
    }
    patterns.push(m[1] ?? m[2] ?? m[3])
  }
  if (patterns.length === 0) throw refused('pnpm-workspace.yaml: `packages:` is empty')
  return patterns
}

const segRegex = seg =>
  new RegExp(`^${seg.replace(/[.+^${}()|[\]\\]/g, '\\$&').replace(/\*/g, '[^/]*').replace(/\?/g, '[^/]')}$`)

function matchSegs(pat, segs) {
  if (pat.length === 0) return segs.length === 0
  const [head, ...rest] = pat
  if (head === '**') {
    for (let i = 0; i <= segs.length; i++) {
      if (segs.slice(0, i).some(s => s.startsWith('.'))) break
      if (matchSegs(rest, segs.slice(i))) return true
    }
    return false
  }
  if (segs.length === 0) return false
  const wild = /[*?]/.test(head)
  if (wild && segs[0].startsWith('.')) return false
  if (wild ? !segRegex(head).test(segs[0]) : head !== segs[0]) return false
  return matchSegs(rest, segs.slice(1))
}

export function patternMatches(pattern, relDir) {
  const body = pattern.replace(/^\.\//, '').replace(/\/+$/, '')
  return matchSegs(body.split('/'), relDir.split('/'))
}

// B: the workspace root is always a project; then positive patterns add, negations remove.
export function expandPatterns(patterns, manifestDirs) {
  const result = new Set(['.'])
  const positives = patterns.filter(p => !p.startsWith('!'))
  const negatives = patterns.filter(p => p.startsWith('!')).map(p => p.slice(1))
  for (const dir of manifestDirs) {
    if (dir === '.') continue
    if (positives.some(p => patternMatches(p, dir)) && !negatives.some(p => patternMatches(p, dir))) result.add(dir)
  }
  return sortStrings(result)
}

// C: every package.json outside node_modules and .git. Symlinked directories aren't followed.
// Directories marked as caches by a CACHEDIR.TAG file (such as Cargo's target/) are skipped.
export function scanManifests(root) {
  const found = []
  const stack = ['.']
  while (stack.length) {
    const rel = stack.pop()
    const abs = path.join(root, rel)
    if (rel !== '.' && fs.existsSync(path.join(abs, 'CACHEDIR.TAG'))) continue
    let entries
    try {
      entries = fs.readdirSync(abs, { withFileTypes: true })
    } catch {
      continue
    }
    for (const e of entries) {
      if (e.isDirectory()) {
        if (e.name === 'node_modules' || e.name === '.git') continue
        stack.push(rel === '.' ? e.name : `${rel}/${e.name}`)
      } else if (e.isFile() && e.name === 'package.json') {
        found.push(rel)
      }
    }
  }
  return sortStrings(found)
}

export function buildInventory(root, pnpmProjects) {
  const patterns = readWorkspacePatterns(fs.readFileSync(path.join(root, 'pnpm-workspace.yaml'), 'utf8'))
  const C = scanManifests(root)
  const B = expandPatterns(patterns, C)
  const A = sortStrings(pnpmProjects.map(p => p.rel))
  const onlyA = A.filter(d => !B.includes(d))
  const onlyB = B.filter(d => !A.includes(d))
  const outside = C.filter(d => !A.includes(d))
  return { patterns, A, B, C, onlyA, onlyB, outside }
}
