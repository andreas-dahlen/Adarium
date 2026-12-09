// Judging a validation run against the baseline run (validation.md#baseline-first-and-verdicts).
// A known failure is never a pass: it's reported as unchanged only when it fails in the same way.

const key = c => `${c.project}:${c.target}`

export function cellVerdict(base, now) {
  if (!now) return base ? 'missing' : 'n/a'
  if (!base) return now.outcome === 'pass' ? 'new-target-pass' : 'new-target-failure'
  if (now.outcome === 'invalid' || base.outcome === 'invalid') return 'invalid'
  const b = base.outcome
  const n = now.outcome
  if (b === 'pass' && n === 'pass') return 'pass'
  if (b === 'pass') return n === 'no-coverage' ? 'regression (tests stopped being discovered)' : 'regression'
  if (b === 'fail' && n === 'fail') return base.signature?.hash === now.signature?.hash ? 'known-failure-unchanged' : 'changed-failure'
  if (b === 'fail' && n === 'pass') return 'fixed'
  if (b === 'no-coverage' && n === 'no-coverage') return 'no-coverage'
  if (b === 'no-coverage' && n === 'pass') return 'fixed'
  return 'changed-failure'
}

// Verdicts that count against the group. Everything else is either a pass or not evidence.
const AGAINST = v => v === 'invalid' || v === 'missing' || v === 'new-target-failure' || v === 'changed-failure' || v.startsWith('regression')

export function compareRuns(baseline, run) {
  const problems = []
  if (!baseline.boundaryOk) problems.push(`baseline run ${baseline.label} didn't meet the isolation boundary`)
  if (!run.boundaryOk) problems.push(`run ${run.label} didn't meet the isolation boundary`)
  if (run.rehearsal?.exit !== 0) problems.push(`run ${run.label}'s rehearsal failed (${run.rehearsal?.cause})`)
  if ((run.generation ?? []).some(g => g.state !== 'ok')) problems.push(`run ${run.label}'s generation steps didn't complete`)
  if (run.workspaceUntouched === false) problems.push('~/dev changed during validation')
  const b = new Map(baseline.matrix.map(c => [key(c), c]))
  const n = new Map(run.matrix.map(c => [key(c), c]))
  const cells = []
  for (const k of [...new Set([...b.keys(), ...n.keys()])].sort()) {
    const base = b.get(k)
    const now = n.get(k)
    const verdict = cellVerdict(base, now)
    cells.push({
      target: k,
      baseline: base?.outcome ?? 'n/a',
      now: now?.outcome ?? 'n/a',
      verdict,
      ...(verdict === 'changed-failure' || verdict.startsWith('regression') || verdict === 'known-failure-unchanged'
        ? { baselineSignature: base?.signature?.lines, nowSignature: now?.signature?.lines }
        : {}),
    })
  }
  const against = cells.filter(c => AGAINST(c.verdict))
  const verdict = problems.length ? 'invalid' : against.length ? 'validation-failed' : 'validated'
  return {
    verdict,
    problems,
    summary: Object.fromEntries([...new Set(cells.map(c => c.verdict))].sort().map(v => [v, cells.filter(c => c.verdict === v).length])),
    against: against.map(c => c.target),
    knownFailures: cells.filter(c => c.verdict === 'known-failure-unchanged').map(c => c.target),
    cells,
  }
}
