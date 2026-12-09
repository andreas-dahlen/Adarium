// Small shared utilities: hashing, path description, atomic writes, child processes.
// Only Node built-ins (references/helper.md#principles).

import { createHash } from 'node:crypto'
import fs from 'node:fs'
import path from 'node:path'
import { spawnSync } from 'node:child_process'

export const sha256 = data => createHash('sha256').update(data).digest('hex')

export const sha256File = abs => sha256(fs.readFileSync(abs))

// Deterministic JSON: object keys sorted at every level, so hashes of records are stable.
export function canonicalJson(value) {
  return JSON.stringify(value, (_key, v) => {
    if (v && typeof v === 'object' && !Array.isArray(v)) {
      return Object.fromEntries(Object.keys(v).sort().map(k => [k, v[k]]))
    }
    return v
  })
}

// Describes one path without following a final symlink: the unit every comparison uses.
export function describePath(abs) {
  let st
  try {
    st = fs.lstatSync(abs)
  } catch (err) {
    if (err.code === 'ENOENT' || err.code === 'ENOTDIR') return { type: 'absent' }
    throw err
  }
  if (st.isSymbolicLink()) {
    return { type: 'symlink', target: fs.readlinkSync(abs), resolves: fs.existsSync(abs) }
  }
  if (st.isFile()) {
    return { type: 'file', mode: st.mode & 0o7777, size: st.size, sha256: sha256File(abs) }
  }
  if (st.isDirectory()) return { type: 'dir' }
  return { type: 'other' }
}

// Two descriptions are the same state if type, content (or link text) and mode match.
export function sameDescription(a, b) {
  if (!a || !b || a.type !== b.type) return false
  if (a.type === 'file') return a.sha256 === b.sha256 && a.mode === b.mode
  if (a.type === 'symlink') return a.target === b.target
  return true
}

// Atomic write: temporary file in the same directory, fsync, rename. Never writes through
// a symlink, and only ever used for paths the caller has already confined to the run directory.
export function atomicWrite(abs, data) {
  const dir = path.dirname(abs)
  const tmp = path.join(dir, `.${path.basename(abs)}.depstate-${process.pid}.tmp`)
  let fd
  try {
    fd = fs.openSync(tmp, 'wx', 0o644)
    fs.writeSync(fd, data)
    fs.fsyncSync(fd)
    fs.closeSync(fd)
    fd = undefined
    const existing = describePath(abs)
    if (existing.type === 'symlink') throw new Error(`refusing to write through a symlink: ${abs}`)
    fs.renameSync(tmp, abs)
  } catch (err) {
    if (fd !== undefined) fs.closeSync(fd)
    fs.rmSync(tmp, { force: true })
    throw err
  }
}

export const atomicWriteJson = (abs, value) => atomicWrite(abs, `${JSON.stringify(value, null, 2)}\n`)

export function readJson(abs) {
  return JSON.parse(fs.readFileSync(abs, 'utf8'))
}

// Runs a read-only child process. stdin is closed so nothing can wait at a prompt.
export function run(cmd, args, { cwd, env = process.env, maxBuffer = 256 * 1024 * 1024 } = {}) {
  const res = spawnSync(cmd, args, { cwd, env, stdio: ['ignore', 'pipe', 'pipe'], encoding: 'utf8', maxBuffer })
  if (res.error) throw res.error
  return { status: res.status, signal: res.signal, stdout: res.stdout, stderr: res.stderr }
}

export const sortStrings = values => [...values].sort((a, b) => (a < b ? -1 : a > b ? 1 : 0))
