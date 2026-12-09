// Read-only git: status, tracked files, ignore checks. Nothing here changes repository state;
// status uses --no-optional-locks so it doesn't refresh the index.

import { refused } from './errors.mjs'
import { run } from './util.mjs'

function git(root, args) {
  const res = run('git', ['--no-optional-locks', ...args], { cwd: root })
  return res
}

// Parses `git status --porcelain=v2 -z --untracked-files=all` into entries.
export function gitStatus(root) {
  const res = git(root, ['status', '--porcelain=v2', '-z', '--untracked-files=all'])
  if (res.status !== 0) throw refused(`git status failed in ${root}: ${res.stderr.trim()}`)
  const fields = res.stdout.split('\0')
  const entries = []
  for (let i = 0; i < fields.length; i++) {
    const f = fields[i]
    if (!f) continue
    const kind = f[0]
    if (kind === '#') continue
    if (kind === '?' || kind === '!') {
      entries.push({ kind, xy: kind === '?' ? '??' : '!!', path: f.slice(2) })
    } else if (kind === '1') {
      const parts = f.split(' ')
      entries.push({ kind, xy: parts[1], path: parts.slice(8).join(' ') })
    } else if (kind === '2') {
      const parts = f.split(' ')
      entries.push({ kind, xy: parts[1], path: parts.slice(9).join(' '), orig: fields[++i] })
    } else if (kind === 'u') {
      const parts = f.split(' ')
      entries.push({ kind, xy: parts[1], path: parts.slice(10).join(' ') })
    } else {
      throw refused(`unrecognised git status entry: ${JSON.stringify(f)}`)
    }
  }
  return { raw: res.stdout, entries }
}

export function trackedFiles(root) {
  const res = git(root, ['ls-files', '-z'])
  if (res.status !== 0) throw refused(`git ls-files failed: ${res.stderr.trim()}`)
  return new Set(res.stdout.split('\0').filter(Boolean))
}

// Files git would list as source: tracked plus untracked-not-ignored.
export function sourceFiles(root) {
  const res = git(root, ['ls-files', '-z', '-co', '--exclude-standard'])
  if (res.status !== 0) throw refused(`git ls-files failed: ${res.stderr.trim()}`)
  return res.stdout.split('\0').filter(Boolean)
}

export function ignoredAmong(root, paths) {
  if (paths.length === 0) return new Set()
  // -z needs --stdin, and the helper keeps stdin closed; these are plain workspace paths.
  const res = git(root, ['-c', 'core.quotePath=false', 'check-ignore', '--', ...paths])
  if (res.status !== 0 && res.status !== 1) throw refused(`git check-ignore failed: ${res.stderr.trim()}`)
  return new Set(res.stdout.split('\n').filter(Boolean))
}

// The git state of one path, given a status index, the tracked set and the ignored set.
export function gitStateOf(rel, { statusByPath, tracked, ignored, exists }) {
  const st = statusByPath.get(rel)
  if (st) {
    if (st.kind === '?') return 'untracked'
    const [x, y] = st.xy
    if (x !== '.' && x !== '?') return 'tracked-staged'
    if (y !== '.') return 'tracked-modified'
  }
  if (tracked.has(rel)) return 'tracked-clean'
  if (!exists) return 'absent'
  if (ignored.has(rel)) return 'ignored'
  return 'untracked'
}
