// Workspace root, state directory and path safety (references/rollback.md#write-safety).

import fs from 'node:fs'
import os from 'node:os'
import path from 'node:path'
import { refused, usageError } from './errors.mjs'
import { run } from './util.mjs'

export const isInside = (child, parent) => {
  const rel = path.relative(parent, child)
  return rel === '' || (!rel.startsWith('..') && !path.isAbsolute(rel))
}

// The workspace root: --root if given, otherwise git's top level for the current directory.
// It must contain pnpm-workspace.yaml. Returned as a real path.
export function resolveWorkspaceRoot(rootOption) {
  let root = rootOption
  if (!root) {
    const res = run('git', ['rev-parse', '--show-toplevel'], { cwd: process.cwd() })
    if (res.status !== 0) throw refused('not inside a git repository; pass --root or run from the workspace')
    root = res.stdout.trim()
  }
  let real
  try {
    real = fs.realpathSync(root)
  } catch {
    throw refused(`workspace root does not exist: ${root}`)
  }
  if (!fs.existsSync(path.join(real, 'pnpm-workspace.yaml'))) {
    throw refused(`no pnpm-workspace.yaml in ${real}: not a pnpm workspace root`)
  }
  return real
}

// Run state lives outside the repository. DEPSTATE_STATE_DIR overrides the location (tests).
export function resolveStateRoot(workspaceRoot) {
  const dir = process.env.DEPSTATE_STATE_DIR || path.join(os.homedir(), '.local', 'state', 'claude-update-dependencies')
  const abs = path.resolve(dir)
  if (workspaceRoot && isInside(abs, workspaceRoot)) {
    throw refused(`state directory ${abs} is inside the workspace ${workspaceRoot}; run state must stay outside the repository`)
  }
  return abs
}

const RUN_ID = /^[A-Za-z0-9][A-Za-z0-9._-]{0,63}$/

export function checkRunId(id) {
  if (!RUN_ID.test(id) || id.includes('..')) throw usageError(`invalid run id: ${id}`)
  return id
}

export function newRunId(date = new Date()) {
  const p = n => String(n).padStart(2, '0')
  return `${date.getFullYear()}${p(date.getMonth() + 1)}${p(date.getDate())}-${p(date.getHours())}${p(date.getMinutes())}${p(date.getSeconds())}`
}

// A workspace-relative path from user input or a record: no absolute paths, no '..',
// must stay inside the root, and no parent component may be a symlink.
export function safeRelative(root, rel) {
  if (typeof rel !== 'string' || rel === '' || path.isAbsolute(rel)) throw usageError(`not a workspace-relative path: ${rel}`)
  const norm = path.normalize(rel)
  if (norm.split(path.sep).includes('..')) throw usageError(`path contains '..': ${rel}`)
  const abs = path.join(root, norm)
  if (!isInside(abs, root)) throw usageError(`path resolves outside the workspace: ${rel}`)
  let cur = root
  const parts = norm.split(path.sep)
  for (const part of parts.slice(0, -1)) {
    cur = path.join(cur, part)
    let st
    try {
      st = fs.lstatSync(cur)
    } catch {
      break
    }
    if (st.isSymbolicLink()) throw usageError(`a parent component is a symlink: ${path.relative(root, cur)}`)
  }
  return norm
}
