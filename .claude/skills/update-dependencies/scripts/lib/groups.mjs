// Group bookkeeping in run.json: the preview chain, approvals and invalidation
// (references/helper.md#group-states). Pure functions over the run object; the caller writes it.

import { refused, usageError } from './errors.mjs'

const GROUP_ID = /^[A-Za-z0-9][A-Za-z0-9._-]{0,31}$/

export const currentAttempt = g => g.attempts.find(a => a.n === g.current) ?? null

export function findGroup(run, id) {
  return run.groups.find(g => g.id === id) ?? null
}

// Where a new or re-previewed group may build. Returns { kind, id } for its base.
export function resolveBase(run, groupId, baseOption, specKind) {
  if (!GROUP_ID.test(groupId)) throw usageError(`invalid group id ${groupId}`)
  const existing = findGroup(run, groupId)
  if (existing) {
    if (existing.state === 'deferred') throw refused(`group ${groupId} is deferred; a deferred group isn't previewed again in this run (start a new run)`)
    if (baseOption && baseOption !== existing.base) throw refused(`group ${groupId} is built on ${existing.base}; its base can't change (start a new group instead)`)
    return existing.base
  }
  if (run.groups.length === 0) {
    if ((baseOption ?? 'baseline') !== 'baseline') throw refused('the first group builds on the baseline')
    return 'baseline'
  }
  if (specKind === 'refresh') throw refused('a refresh (G0) is always the first group and on its own')
  // A deferred group is left out of the chain: a new group builds on the last group that isn't
  // deferred, or on the baseline when every earlier group is.
  const last = run.groups.filter(g => g.state !== 'deferred').at(-1)
  if (!last) {
    if ((baseOption ?? 'baseline') !== 'baseline') throw refused(`group ${groupId} must build on the baseline: every earlier group is deferred`)
    return 'baseline'
  }
  const base = baseOption ?? last.id
  if (base !== last.id) throw refused(`group ${groupId} must build on the preceding group, ${last.id}`)
  if (!APPROVED_OR_BEYOND.has(last.state)) throw refused(`group ${groupId} builds on ${last.id}'s approved result, but ${last.id} is '${last.state}'`)
  return base
}

// Marks every group after index i as needs-replan and voids its approval. A deferred group stays
// deferred: deferral is final for the run, and nothing builds on a deferred group.
export function invalidateAfter(run, index, reason) {
  for (const g of run.groups.slice(index + 1)) {
    if (g.state === 'deferred') continue
    if (g.state !== 'needs-replan' || g.approval) {
      g.state = 'needs-replan'
      g.approval = null
      g.replanReason = reason
    }
  }
}

export function invalidateAll(run, reason) {
  invalidateAfter(run, -1, reason)
}

// Re-checks the chain: a group whose base group no longer has the result it was previewed on
// needs a new preview. (Whether the base is approved is checked when this group is approved and
// applied: a new plan version voids approvals without invalidating the previews built on them.)
// Returns true if anything changed.
export function refreshChain(run) {
  let changed = false
  run.groups.forEach((g, i) => {
    if (g.base === 'baseline' || g.state === 'needs-replan' || g.state === 'planned' || g.state === 'deferred') return
    const base = findGroup(run, g.base)
    const attempt = currentAttempt(g)
    const baseAttempt = base && currentAttempt(base)
    const intact = base && base.state !== 'needs-replan' && base.state !== 'rolled-back' && attempt && baseAttempt && attempt.basePreviewHash === baseAttempt.previewHash
    if (!intact) {
      invalidateAfter(run, i - 1, `its base ${g.base} changed`)
      changed = true
    }
  })
  return changed
}

// The groups that may be deferred: not yet approved, and never applied.
export const DEFERRABLE = new Set(['planned', 'previewed', 'preview-failed', 'needs-replan'])

// Defers a group at the end of the chain: it leaves the chain for the rest of the run, with the
// user's words and the preview it set aside. Refused when a later group exists, because deferring
// would change that group's base under it.
export function deferGroup(run, groupId, quote, at) {
  const g = findGroup(run, groupId)
  if (!g) throw refused(`no group ${groupId}`)
  if (!DEFERRABLE.has(g.state)) throw refused(`group ${groupId} is '${g.state}'; only a planned, previewed, preview-failed or needs-replan group can be deferred`)
  const later = run.groups.slice(run.groups.indexOf(g) + 1)
  if (later.length) throw refused(`group ${groupId} has later groups (${later.map(x => x.id).join(', ')}); deferring it would change their base`)
  const a = currentAttempt(g)
  g.deferral = { quote, previewHash: a?.previewHash ?? null, attempt: a?.n ?? null, at }
  g.state = 'deferred'
  g.approval = null
  delete g.replanReason
  return g
}

// States in which a group's approval still stands (it may have moved on to validation or apply).
export const APPROVED_OR_BEYOND = new Set(['approved', 'validated', 'validation-failed', 'rehearsal-failed', 'checkpointed', 'applying', 'partial', 'applied', 'postcheck-failed', 'complete'])
