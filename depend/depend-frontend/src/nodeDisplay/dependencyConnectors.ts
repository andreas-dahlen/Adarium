import type { Analysis } from '../types/api/generated/Analysis.ts'
import type { DependencyEdge } from '../types/api/generated/DependencyEdge.ts'
import type { Violation } from '../types/api/generated/Violation.ts'

/*
What the dependency layer draws, derived from an analysis. Pure: no DOM, no
geometry.

Imports are lifted to what is visible: each end of an edge is replaced by
the node that stands for it on screen (`visibleRepresentatives`), which is
the file itself, or the outermost collapsed folder above it. Imports are then
grouped into one connector per visible source and target. A connector's
visible ends are presentation only; what it refers to is its file-to-file
pairs, which collapsing never changes (plan, *Imports: pairs and groups*).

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

/** The ordered pair of an edge's own ends: file node ids, never the folders
a connector is lifted to. */
export interface FilePair {
  readonly sourceId: string
  readonly targetId: string
}

/**
One connector: every resolved import from one visible node to another. It is
a presentation of those imports, not a dependency of its own: the imports are
`edges`, kept whole and in the analysis's order.
*/
export interface DependencyConnector {
  /** Unique within one analysis, for rendering only; never stored. Built
  from the visible ends' node ids, never from edge ids. */
  readonly key: string
  /** The visible node the imports start at: the importing file, or the
  collapsed folder that stands for it. */
  readonly sourceId: string
  /** The visible node the imports end at: the imported file, or the
  collapsed folder that stands for it. The same as `sourceId` only for a
  visible file's self-import. */
  readonly targetId: string
  /** The most severe status among `edges`. */
  readonly status: DependencyStatus
  /** How many of `edges` have each status. Imports, not pairs of files. */
  readonly counts: Readonly<Record<DependencyStatus, number>>
  /** At least one, in the analysis's order. */
  readonly edges: readonly ConnectorEdge[]
  /** The distinct file pairs of `edges`, in the order of their first edge.
  The connector's identity: what a selection of it would hold. */
  readonly pairs: readonly FilePair[]
}

const severity: Record<DependencyStatus, number> = {
  allowed: 0,
  unclassified: 1,
  disallowed: 2,
}

/** The more severe of two statuses. */
export function worseStatus(a: DependencyStatus, b: DependencyStatus): DependencyStatus {
  return severity[b] > severity[a] ? b : a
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
The analysis's resolved edges, lifted to their visible ends and grouped into
one connector per visible source and target. `representatives` maps a node
id to the node that stands for it; an id it doesn't hold stands for itself,
so without one nothing is lifted.

- Unresolved edges (`targetId: null`) have no file to connect to and are
  left out.
- An import within a collapsed folder, whose two ends are lifted to the same
  folder, is left out: it has no direction to draw. A visible file's
  self-import isn't lifted, and stays.

Connectors come in drawing order: by status, allowed first, so the more
severe ones are drawn on top; within a status, in the order of their first
edge.
*/
export function dependencyConnectors(
  analysis: Analysis,
  representatives: ReadonlyMap<string, string> = new Map(),
): DependencyConnector[] {
  const violations = new Map(analysis.violations.map(violation => [violation.edgeId, violation]))
  const visible = (id: string) => representatives.get(id) ?? id

  const grouped = new Map<string, { sourceId: string; targetId: string; edges: ConnectorEdge[] }>()
  for (const edge of analysis.edges) {
    if (edge.targetId === null) continue
    const sourceId = visible(edge.sourceId)
    const targetId = visible(edge.targetId)
    const isLifted = sourceId !== edge.sourceId || targetId !== edge.targetId
    if (isLifted && sourceId === targetId) continue

    const violation = violations.get(edge.id)
    const member: ConnectorEdge = { edge, violation, status: dependencyStatus(violation) }
    const key = connectorKey(sourceId, targetId)
    const group = grouped.get(key)
    if (group === undefined) grouped.set(key, { sourceId, targetId, edges: [member] })
    else group.edges.push(member)
  }

  return inDrawingOrder(
    Array.from(grouped, ([key, { sourceId, targetId, edges }]) => connectorOf(key, sourceId, targetId, edges)),
  )
}

/**
One connector from its key, its visible ends and its edges (at least one, in
the analysis's order). Its status, counts and pairs are worked out from the
edges here, and only here, so that a connector narrowed to some of its edges
is built the same way as a full one.
*/
export function connectorOf(
  key: string,
  sourceId: string,
  targetId: string,
  edges: readonly ConnectorEdge[],
): DependencyConnector {
  const counts: Record<DependencyStatus, number> = { allowed: 0, unclassified: 0, disallowed: 0 }
  let status: DependencyStatus = 'allowed'
  const pairs: FilePair[] = []
  /** The keys of `pairs`, so each pair is kept once, at its first edge. */
  const pairKeys = new Set<string>()
  for (const member of edges) {
    counts[member.status] += 1
    status = worseStatus(status, member.status)
    const { sourceId: pairSource, targetId: pairTarget } = member.edge
    // Connectors hold resolved edges only.
    if (pairTarget === null) continue
    const pairKey = connectorKey(pairSource, pairTarget)
    if (pairKeys.has(pairKey)) continue
    pairKeys.add(pairKey)
    pairs.push({ sourceId: pairSource, targetId: pairTarget })
  }
  return { key, sourceId, targetId, status, counts, edges, pairs }
}

/** Connectors in drawing order: by status, allowed first, so the more severe
ones are drawn on top. Stable: equal statuses keep their order. */
export function inDrawingOrder(connectors: readonly DependencyConnector[]): DependencyConnector[] {
  return connectors.toSorted((a, b) => severity[a.status] - severity[b.status])
}

/** NUL can't occur in a path, so no two pairs of ids share a key. */
function connectorKey(sourceId: string, targetId: string): string {
  return `${sourceId}\0${targetId}`
}
