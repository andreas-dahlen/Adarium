import type { Violation } from '@generated/Violation.ts'

/*
The status of an import, shared by everything that shows imports or their
violations: the dependency connectors, the collapsed folders' indicators and
the visibility switches.

A status is read from the violation the backend attached to the import, never
worked out from the rules here (`docs/doc.design.md`, *Rule Evaluation*): no
violation means the import is allowed.
*/

/**
- `allowed`: no violation.
- `disallowed`: a `disallowed-import` violation. Both files are classified
  and no rule allows the import.
- `unclassified`: one of the `undefined-*` violations. A file has no
  namespace, so the rules haven't decided the import.
*/
export type DependencyStatus = 'allowed' | 'unclassified' | 'disallowed'

/** Which statuses are shown, one switch each. */
export type ShownStatuses = Readonly<Record<DependencyStatus, boolean>>

const severity: Record<DependencyStatus, number> = {
  allowed: 0,
  unclassified: 1,
  disallowed: 2,
}

/** The more severe of two statuses. */
export function worseStatus(a: DependencyStatus, b: DependencyStatus): DependencyStatus {
  return severity[b] > severity[a] ? b : a
}

/** Orders statuses from least to most severe: negative when `a` is less
severe than `b`, zero when they are the same. */
export function compareSeverity(a: DependencyStatus, b: DependencyStatus): number {
  return severity[a] - severity[b]
}

/** The status the analysis gives an edge with this violation (or none). */
export function dependencyStatus(violation: Violation | undefined): DependencyStatus {
  if (!violation) return 'allowed'
  switch (violation.kind) {
    case 'disallowed-import':
      return 'disallowed'
    case 'undefined-both-namespaces':
    case 'undefined-source-namespace':
    case 'undefined-dependency-namespace':
      return 'unclassified'
  }
}
