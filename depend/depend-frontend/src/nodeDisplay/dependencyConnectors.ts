import type { Analysis } from '../types/api/generated/Analysis.ts'
import type { DependencyEdge } from '../types/api/generated/DependencyEdge.ts'
import type { Violation } from '../types/api/generated/Violation.ts'

/*
What the dependency layer draws, derived from an analysis. Pure: no DOM, no
geometry.

An edge's status is read from the violation the backend attached to it, never
worked out from the rules here (`docs/design.md`, *Rule Evaluation*): no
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

/** One import edge, with the violation the analysis reported for it. */
export interface ConnectorEdge {
  /** The analysis's own edge. Its `id` is valid only within this analysis. */
  readonly edge: DependencyEdge
  readonly violation: Violation | undefined
  readonly status: DependencyStatus
}

/**
One connector: every resolved import from one file of another. It is a
presentation of those imports, not a dependency of its own: the imports are
`edges`, kept whole and in the analysis's order.
*/
export interface DependencyConnector {
  /** Unique within one analysis. Built from node ids, never from edge ids. */
  readonly key: string
  /** The importing file's node id. */
  readonly sourceId: string
  /** The imported file's node id; the same as `sourceId` for a self-import. */
  readonly targetId: string
  /** The most severe status among `edges`. */
  readonly status: DependencyStatus
  /** At least one. */
  readonly edges: readonly ConnectorEdge[]
}

const severity: Record<DependencyStatus, number> = {
  allowed: 0,
  unclassified: 1,
  disallowed: 2,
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

/**
The analysis's resolved edges, grouped into one connector per source and
target. Unresolved edges (`targetId: null`) have no file to connect to and
are left out.

Connectors come in drawing order: by status, allowed first, so the more
severe ones are drawn on top; within a status, in the order of their first
edge.
*/
export function dependencyConnectors(analysis: Analysis): DependencyConnector[] {
  const violations = new Map(analysis.violations.map(violation => [violation.edgeId, violation]))

  const grouped = new Map<string, { sourceId: string; targetId: string; edges: ConnectorEdge[] }>()
  for (const edge of analysis.edges) {
    if (edge.targetId === null) continue
    const violation = violations.get(edge.id)
    const member: ConnectorEdge = { edge, violation, status: dependencyStatus(violation) }

    const key = connectorKey(edge.sourceId, edge.targetId)
    const group = grouped.get(key)
    if (group) group.edges.push(member)
    else grouped.set(key, { sourceId: edge.sourceId, targetId: edge.targetId, edges: [member] })
  }

  const connectors = Array.from(grouped, ([key, group]): DependencyConnector => ({
    key,
    ...group,
    status: group.edges.reduce<DependencyStatus>(
      (worst, { status }) => (severity[status] > severity[worst] ? status : worst),
      'allowed',
    ),
  }))
  // Stable: equal statuses keep the edges' order.
  return connectors.toSorted((a, b) => severity[a.status] - severity[b.status])
}

/** NUL can't occur in a path, so no two pairs of ids share a key. */
function connectorKey(sourceId: string, targetId: string): string {
  return `${sourceId}\0${targetId}`
}
