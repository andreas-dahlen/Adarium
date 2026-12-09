// The journaled writer shared by apply and restore (references/rollback.md#how-files-are-written-the-journal).
// It writes into the workspace only paths of the recorded dependency set, one atomic write at a
// time, each only if the file still has the hash the plan expects, updating the journal after
// every entry so an interruption can be seen and resumed.

import fs from 'node:fs'
import path from 'node:path'
import { conflict, faultPoint, refused } from './errors.mjs'
import { safeRelative } from './paths.mjs'
import { atomicWriteJson, readJson, sha256 } from './util.mjs'

export const journalFile = (runDir, opId) => path.join(runDir, 'journal', `${opId}.json`)

export function newOpId(kind) {
  const d = new Date()
  const p = n => String(n).padStart(2, '0')
  return `${kind}-${d.getFullYear()}${p(d.getMonth() + 1)}${p(d.getDate())}-${p(d.getHours())}${p(d.getMinutes())}${p(d.getSeconds())}-${process.pid}`
}

export const currentHash = (root, rel) => {
  const abs = path.join(root, rel)
  const st = fs.lstatSync(abs, { throwIfNoEntry: false })
  if (!st) return null
  if (!st.isFile()) throw refused(`${rel} is not a regular file in the workspace; the helper never writes through links`)
  return sha256(fs.readFileSync(abs))
}

// entries: [{ rel, from: sha|null, to: sha|null, content?: Buffer }] -> journal entries (no content)
export function startJournal(runDir, op) {
  fs.mkdirSync(path.join(runDir, 'journal'), { recursive: true })
  const file = journalFile(runDir, op.opId)
  if (fs.existsSync(file)) throw refused(`journal ${op.opId} already exists`)
  atomicWriteJson(file, op)
}

export const saveJournal = (runDir, op) => atomicWriteJson(journalFile(runDir, op.opId), op)
export const readJournalFile = (runDir, opId) => readJson(journalFile(runDir, opId))

function removeOwnTemps(root, rel) {
  const dir = path.dirname(path.join(root, rel))
  const base = path.basename(rel)
  for (const name of fs.existsSync(dir) ? fs.readdirSync(dir) : []) {
    if (name.startsWith(`.${base}.depstate-`) && name.endsWith('.tmp')) fs.rmSync(path.join(dir, name), { force: true })
  }
}

// One atomic write into the workspace. The final component must not be a symlink, no parent may
// be one (safeRelative), and the file's mode is kept.
function writeIntoWorkspace(root, rel, content) {
  const safe = safeRelative(root, rel)
  const abs = path.join(root, safe)
  const st = fs.lstatSync(abs, { throwIfNoEntry: false })
  if (st?.isSymbolicLink()) throw refused(`${rel} is a symlink; the helper never writes through links`)
  const mode = st ? st.mode & 0o7777 : 0o644
  fs.mkdirSync(path.dirname(abs), { recursive: true })
  const tmp = path.join(path.dirname(abs), `.${path.basename(abs)}.depstate-${process.pid}.tmp`)
  let fd
  try {
    fd = fs.openSync(tmp, 'wx', mode)
    fs.writeSync(fd, content)
    fs.fsyncSync(fd)
    fs.closeSync(fd)
    fd = undefined
    fs.chmodSync(tmp, mode)
    fs.renameSync(tmp, abs)
  } catch (err) {
    if (fd !== undefined) fs.closeSync(fd)
    fs.rmSync(tmp, { force: true })
    throw err
  }
}

function deleteFromWorkspace(root, rel) {
  const safe = safeRelative(root, rel)
  const abs = path.join(root, safe)
  if (fs.lstatSync(abs, { throwIfNoEntry: false })?.isSymbolicLink()) throw refused(`${rel} is a symlink; not deleted`)
  fs.rmSync(abs)
}

// Before resuming: every entry must be where the journal says, or (for the one in progress) at
// its target already. Anything else is a conflict and nothing is written.
export function verifyForResume(root, op) {
  const problems = []
  for (const e of op.entries) {
    const cur = currentHash(root, e.rel)
    if (e.done) {
      if (cur !== e.to) problems.push(`${e.rel}: marked done but has ${cur ?? 'absent'}, expected ${e.to ?? 'absent'}`)
    } else if (cur === e.to) {
      e.done = true // the rename finished before the journal was updated
    } else if (cur !== e.from) {
      problems.push(`${e.rel}: has ${cur ?? 'absent'}, expected ${e.from ?? 'absent'} (not yet written) or ${e.to ?? 'absent'}`)
    }
    removeOwnTemps(root, e.rel)
  }
  if (problems.length) throw conflict(`operation ${op.opId} can't resume: files changed after the interruption. Resolve them by hand, then resume`, problems)
}

// Writes the pending entries in order. contentFor(rel) returns the target bytes (or null to delete).
export function runEntries(root, runDir, op, contentFor) {
  op.entries.forEach((e, i) => {
    if (e.done) return
    const cur = currentHash(root, e.rel)
    if (cur !== e.from) {
      saveJournal(runDir, op)
      throw conflict(`${e.rel} changed before it could be written (has ${cur ?? 'absent'}, expected ${e.from ?? 'absent'}); the operation stops here`, { entry: e.rel })
    }
    const content = contentFor(e.rel)
    if (e.to === null) deleteFromWorkspace(root, e.rel)
    else {
      if (sha256(content) !== e.to) throw refused(`internal: content for ${e.rel} doesn't match the plan`)
      writeIntoWorkspace(root, e.rel, content)
    }
    faultPoint(`${op.kind}:after-rename-${i}`)
    e.done = true
    saveJournal(runDir, op)
    faultPoint(`${op.kind}:after-entry-${i}`)
  })
}
