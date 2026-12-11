import type { Analysis } from '../types/api/generated/Analysis.ts'
import type { DependencyEdge } from '../types/api/generated/DependencyEdge.ts'
import { type DependencyStatus, dependencyStatus, worseStatus } from './dependencyConnectors.ts'

/*
What a collapsed folder shows about the files it hides. Pure, and
independent of the connectors: it is derived from the analysis and the
visible representatives alone.

Two counts, kept apart and never added together:

- violations, a diagnostic: every violation of an import written in a
  hidden file, unresolved imports included, though they have no connector.
  A violation belongs to the source file of its import (contract, *Three
  separate relationships*), so a violation of an import into the folder from
  outside is counted at its source, and shows on the lifted connector;
- files with no namespace, a membership: hidden files whose `namespaces` is
  `null`, which `design.md` calls unclassified. Such a file can have no
  violation at all, for example when it imports nothing.

Statuses are read from violations, as everywhere else, never evaluated.
*/

/** The statuses a violation can give an import: every status but `allowed`. */
export type ViolationStatus = Exclude<DependencyStatus, 'allowed'>

export interface FolderIndicators {
  /** Violation records of imports from its hidden files (not distinct edges). */
  readonly violations: number
  /** The most severe status among those violations; `undefined` without one. */
  readonly worstStatus: DependencyStatus | undefined
  /** `violations` by status: `disallowed-import` records, and `undefined-*`
  records. They add up to `violations`. */
  readonly violationCounts: Readonly<Record<ViolationStatus, number>>
  /** Its hidden files with no namespace in either slot. A count of files,
  not of imports: unrelated to the `unclassified` status of an import. */
  readonly unclassifiedFiles: number
}

/**
The indicators of every collapsed folder that is visible, by node id: the
folders that `representatives` maps hidden nodes to. A folder hidden inside
another collapsed folder has none: its files count at the outermost one. A
collapsed folder with nothing to report is left out.
*/
export function collapsedFolderIndicators(
  analysis: Analysis,
  representatives: ReadonlyMap<string, string>,
): Map<string, FolderIndicators> {
  const indicators = new Map<string, {
    violations: number
    worstStatus: DependencyStatus | undefined
    violationCounts: Record<ViolationStatus, number>
    unclassifiedFiles: number
  }>()
  const entry = (folderId: string) => {
    let found = indicators.get(folderId)
    if (!found) {
      found = { violations: 0, worstStatus: undefined, violationCounts: { disallowed: 0, unclassified: 0 }, unclassifiedFiles: 0 }
      indicators.set(folderId, found)
    }
    return found
  }
  /** The collapsed folder hiding a node, or `undefined` while it is visible. */
  const hiddenBy = (id: string) => {
    const representative = representatives.get(id)
    return representative === undefined || representative === id ? undefined : representative
  }

  // Edge ids join data within this one response only.
  const edges = new Map<string, DependencyEdge>(analysis.edges.map(edge => [edge.id, edge]))
  for (const violation of analysis.violations) {
    const edge = edges.get(violation.edgeId)
    const folderId = edge && hiddenBy(edge.sourceId)
    if (folderId === undefined) continue
    const folder = entry(folderId)
    const status = dependencyStatus(violation)
    folder.violations += 1
    if (status !== 'allowed') folder.violationCounts[status] += 1
    folder.worstStatus = folder.worstStatus === undefined ? status : worseStatus(folder.worstStatus, status)
  }

  for (const node of analysis.nodes) {
    if (node.kind !== 'file' || node.namespaces !== null) continue
    const folderId = hiddenBy(node.id)
    if (folderId !== undefined) entry(folderId).unclassifiedFiles += 1
  }

  return indicators
}
