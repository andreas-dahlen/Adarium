// Run state: the run directory, its lock, run.json and the integrity of the baseline record
// (references/helper.md#run-state). Run directories are created exclusively and never overwritten.

import fs from 'node:fs'
import path from 'node:path'
import { refused } from './errors.mjs'
import { atomicWriteJson, readJson, sha256File } from './util.mjs'

export const SCHEMA = 1

export function runPaths(runDir) {
  return {
    dir: runDir,
    runJson: path.join(runDir, 'run.json'),
    lock: path.join(runDir, 'lock'),
    baseline: path.join(runDir, 'baseline'),
    files: path.join(runDir, 'baseline', 'files'),
    record: path.join(runDir, 'baseline', 'record.json'),
    list: path.join(runDir, 'baseline', 'list.json'),
  }
}

export function createRunDir(stateRoot, runId) {
  fs.mkdirSync(stateRoot, { recursive: true })
  const dir = path.join(stateRoot, runId)
  try {
    fs.mkdirSync(dir)
  } catch (err) {
    if (err.code === 'EEXIST') throw refused(`run ${runId} already exists in ${stateRoot}; existing run state is never overwritten`)
    throw err
  }
  return dir
}

function pidAlive(pid) {
  try {
    process.kill(pid, 0)
    return true
  } catch (err) {
    return err.code === 'EPERM'
  }
}

export function lockHolder(runDir) {
  const file = runPaths(runDir).lock
  if (!fs.existsSync(file)) return null
  let holder
  try {
    holder = JSON.parse(fs.readFileSync(file, 'utf8'))
  } catch {
    holder = { unreadable: true }
  }
  return { ...holder, alive: typeof holder.pid === 'number' ? pidAlive(holder.pid) : false }
}

function lockMessage(runDir, h) {
  const id = path.basename(runDir)
  if (h.alive) return `run ${id} is locked by process ${h.pid} (${h.command}, since ${h.startedAt})`
  return `run ${id} has a stale lock from process ${h.pid ?? '?'} (${h.command ?? 'unknown command'}): a command was interrupted. Inspect the run with \`status\`; remove ${runPaths(runDir).lock} by hand once you've checked it`
}

// Takes the run's single-writer lock. Returns a release function.
export function acquireLock(runDir, command) {
  const file = runPaths(runDir).lock
  let fd
  try {
    fd = fs.openSync(file, 'wx', 0o644)
  } catch (err) {
    if (err.code === 'EEXIST') throw refused(lockMessage(runDir, lockHolder(runDir)))
    throw err
  }
  fs.writeSync(fd, JSON.stringify({ pid: process.pid, command, startedAt: new Date().toISOString() }))
  fs.fsyncSync(fd)
  fs.closeSync(fd)
  return () => fs.rmSync(file, { force: true })
}

export function refuseIfLocked(runDir) {
  const h = lockHolder(runDir)
  if (h) throw refused(lockMessage(runDir, h))
}

export function writeRunJson(runDir, run) {
  atomicWriteJson(runPaths(runDir).runJson, run)
}

export function readRunJson(runDir) {
  const p = runPaths(runDir)
  if (!fs.existsSync(p.runJson)) throw refused(`run ${path.basename(runDir)} has no run.json: incomplete or not a run directory`)
  let run
  try {
    run = readJson(p.runJson)
  } catch (err) {
    throw refused(`run ${path.basename(runDir)}: run.json is unreadable (${err.message})`)
  }
  if (run?.schema !== SCHEMA || typeof run.status !== 'string' || typeof run.runId !== 'string') {
    throw refused(`run ${path.basename(runDir)}: run.json has an unrecognised structure (schema ${JSON.stringify(run?.schema)})`)
  }
  return run
}

// The record files are only trusted if their hashes match what run.json recorded.
export function recordIntegrity(runDir, run) {
  const p = runPaths(runDir)
  const problems = []
  for (const [label, file, expected] of [
    ['baseline/record.json', p.record, run.baseline?.recordSha256],
    ['baseline/list.json', p.list, run.baseline?.listSha256],
  ]) {
    if (!expected) problems.push(`${label}: no hash recorded`)
    else if (!fs.existsSync(file)) problems.push(`${label}: missing`)
    else if (sha256File(file) !== expected) problems.push(`${label}: content doesn't match its recorded hash`)
  }
  return problems
}

// The baseline copies must match the hashes in the record.
export function copyIntegrity(runDir, record) {
  const problems = []
  for (const [rel, desc] of Object.entries(record.dependencyFiles)) {
    if (desc.type !== 'file') continue
    const copy = path.join(runPaths(runDir).files, rel)
    if (!fs.existsSync(copy)) problems.push(`baseline/files/${rel}: missing`)
    else if (sha256File(copy) !== desc.sha256) problems.push(`baseline/files/${rel}: doesn't match the recorded hash`)
  }
  return problems
}

// A run that commands other than `status` may use: initialised, unlocked, intact.
export function loadReadyRun(runDir) {
  const run = readRunJson(runDir)
  refuseIfLocked(runDir)
  if (run.status !== 'ready') {
    throw refused(`run ${run.runId} is '${run.status}': its initialisation didn't complete. It can't be used; inspect it with \`status\` and start a new run`)
  }
  const problems = recordIntegrity(runDir, run)
  if (problems.length) throw refused(`run ${run.runId}: run state is damaged: ${problems.join('; ')}`)
  const p = runPaths(runDir)
  const record = readJson(p.record)
  const copies = copyIntegrity(runDir, record)
  if (copies.length) throw refused(`run ${run.runId}: baseline copies are damaged: ${copies.join('; ')}`)
  return { run, record, list: readJson(p.list) }
}

export function listRuns(stateRoot) {
  if (!fs.existsSync(stateRoot)) return []
  return fs
    .readdirSync(stateRoot, { withFileTypes: true })
    .filter(e => e.isDirectory())
    .map(e => {
      const dir = path.join(stateRoot, e.name)
      try {
        const run = readRunJson(dir)
        return { runId: e.name, status: run.status, createdAt: run.createdAt, root: run.root, locked: Boolean(lockHolder(dir)) }
      } catch (err) {
        return { runId: e.name, status: 'unreadable', problem: err.message }
      }
    })
    .sort((a, b) => (a.runId < b.runId ? -1 : 1))
}
