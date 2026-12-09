// The effective baseline: the recorded baseline plus any files the user adopted with
// `ack --rebaseline`. The record itself is never rewritten; each rebaseline is a numbered overlay
// in baseline/rebased/<k>/ listed in run.json (references/helper.md#run-state).

import fs from 'node:fs'
import path from 'node:path'
import { refused } from './errors.mjs'
import { runPaths } from './state.mjs'
import { sha256File } from './util.mjs'

export const rebasedDir = (runDir, k) => path.join(runDir, 'baseline', 'rebased', String(k))

export function effectiveBaseline(runDir, run, record) {
  const eff = structuredClone(record)
  const copies = new Map()
  for (const [rel, d] of Object.entries(record.dependencyFiles)) {
    if (d.type === 'file') copies.set(rel, path.join(runPaths(runDir).files, rel))
  }
  let listFile = runPaths(runDir).list
  for (const rb of run.rebaselines ?? []) {
    eff.dependencyFiles[rb.path] = { ...rb.desc, git: rb.gitXy ? 'rebaselined-dirty' : 'rebaselined-clean' }
    if (rb.desc.type === 'file') copies.set(rb.path, path.join(rebasedDir(runDir, rb.k), rb.path))
    else copies.delete(rb.path)
    for (const t of eff.fileTargets) if (t.packageJson === rb.path) t.dependencyFields = rb.dependencyFields ?? null
    if (rb.gitXy) eff.dirty[rb.path] = { xy: rb.gitXy, state: rb.desc }
    else delete eff.dirty[rb.path]
    if (rb.listSha256) listFile = path.join(rebasedDir(runDir, rb.k), 'list.json')
  }
  return { record: eff, copies, listFile }
}

export function rebaseIntegrity(runDir, run) {
  const problems = []
  for (const rb of run.rebaselines ?? []) {
    if (rb.desc.type === 'file') {
      const f = path.join(rebasedDir(runDir, rb.k), rb.path)
      if (!fs.existsSync(f) || sha256File(f) !== rb.desc.sha256) problems.push(`baseline/rebased/${rb.k}/${rb.path}: missing or doesn't match its recorded hash`)
    }
    if (rb.listSha256) {
      const f = path.join(rebasedDir(runDir, rb.k), 'list.json')
      if (!fs.existsSync(f) || sha256File(f) !== rb.listSha256) problems.push(`baseline/rebased/${rb.k}/list.json: missing or doesn't match its recorded hash`)
    }
  }
  return problems
}

// The effective baseline's dependency files as bytes, each verified against its hash.
export function baselineFiles(runDir, run, record) {
  const { record: eff, copies } = effectiveBaseline(runDir, run, record)
  const files = new Map()
  for (const [rel, abs] of copies) {
    const content = fs.readFileSync(abs)
    const expected = eff.dependencyFiles[rel].sha256
    if (sha256File(abs) !== expected) throw refused(`baseline copy of ${rel} doesn't match its recorded hash`)
    files.set(rel, content)
  }
  return files
}
