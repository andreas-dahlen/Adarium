// Versioned plans (decided 2026-12-09): each recorded plan is an immutable snapshot in run state,
// plans/v<N>.md, never overwritten. Its run.json entry binds the plan text (sha256) to each group's
// current preview hash. Approvals name both the plan version and the preview hash; recording a
// new version voids approvals bound to an older one (references/helper.md#plans).

import fs from 'node:fs'
import path from 'node:path'
import { refused, usageError } from './errors.mjs'
import { currentAttempt } from './groups.mjs'
import { sha256, sha256File } from './util.mjs'

export const planFile = (runDir, version) => path.join(runDir, 'plans', `v${version}.md`)

export const latestPlan = run => (run.plans ?? []).at(-1) ?? null

// Writes the snapshot exclusively. Returns the run.json entry; the caller records it.
export function writePlanSnapshot(runDir, run, text) {
  if (typeof text !== 'string' || text.trim() === '') throw usageError('the plan text is empty')
  const version = (run.plans?.length ?? 0) + 1
  const file = planFile(runDir, version)
  fs.mkdirSync(path.dirname(file), { recursive: true })
  const fd = fs.openSync(file, 'wx', 0o444) // exclusive: a plan version is never overwritten
  fs.writeSync(fd, text)
  fs.fsyncSync(fd)
  fs.closeSync(fd)
  return {
    version,
    file: path.relative(runDir, file),
    sha256: sha256(text),
    at: new Date().toISOString(),
    groups: run.groups.map(g => ({ id: g.id, state: g.state, previewHash: currentAttempt(g)?.previewHash ?? null })),
  }
}

// After a new plan is recorded: approvals bound to an older version are void. A group that was
// approved or validated goes back to 'previewed' (its preview still stands; it needs a new approval).
export function voidStaleApprovals(run, version) {
  const voided = []
  for (const g of run.groups) {
    if (g.approval && g.approval.planVersion !== version) {
      if (['approved', 'validated', 'validation-failed', 'rehearsal-failed'].includes(g.state)) {
        g.state = 'previewed'
        g.validation = null
        g.approval = null
        voided.push(g.id)
      }
    }
  }
  return voided
}

export function planIntegrity(runDir, run) {
  const problems = []
  for (const p of run.plans ?? []) {
    const file = path.join(runDir, p.file)
    if (!fs.existsSync(file) || sha256File(file) !== p.sha256) problems.push(`${p.file}: missing or doesn't match its recorded hash`)
  }
  return problems
}

// An approval must name the latest plan version, and that plan must bind this group to this preview.
export function checkPlanBinding(runDir, run, groupId, previewHash, planVersion) {
  const latest = latestPlan(run)
  if (!latest) throw refused('no plan has been recorded; record the plan shown to the user first (`plan record`)')
  const v = Number(planVersion)
  if (!Number.isInteger(v)) throw usageError('--plan must be a plan version number')
  if (v !== latest.version) throw refused(`plan v${v} isn't the current plan (v${latest.version}); approvals bind to the current plan`)
  const problems = planIntegrity(runDir, { plans: [latest] })
  if (problems.length) throw refused(`plan v${v} is damaged: ${problems.join('; ')}`)
  const entry = latest.groups.find(g => g.id === groupId)
  if (!entry) throw refused(`plan v${v} doesn't include group ${groupId}; record a new plan version that does`)
  if (entry.previewHash !== previewHash) throw refused(`plan v${v} shows group ${groupId} with preview ${entry.previewHash}, not ${previewHash}; record a new plan version for the current preview`)
  return latest
}
