import { connectorOf, type DependencyConnector, type DependencyStatus, inDrawingOrder } from './dependencyConnectors.ts'
import type { FolderIndicators } from './collapsedFolderIndicators.ts'

/*
What the visibility switches let through. Pure, and applied after the
derivations: `dependencyConnectors` and `collapsedFolderIndicators` always
derive everything, and these filters choose what is drawn. Nothing here
changes the analysis or the full derived data.

A connector is filtered by its imports, never by its status, which is only
the worst of them: a connector holding allowed and disallowed imports stays
while either kind is shown, narrowed to the imports that are.
*/

/** Which statuses are shown, one switch each. */
export type ShownStatuses = Readonly<Record<DependencyStatus, boolean>>

/**
The connectors with only the imports whose status is shown. A connector with
all its imports shown is passed through unchanged; one with some is rebuilt
from them, under the same key, so its status, counts and pairs describe what
is drawn; one with none is left out. Returned in drawing order, since
narrowing can lower a connector's status.
*/
export function shownConnectors(
  connectors: readonly DependencyConnector[],
  shown: ShownStatuses,
): DependencyConnector[] {
  const kept: DependencyConnector[] = []
  for (const connector of connectors) {
    const edges = connector.edges.filter(({ status }) => shown[status])
    if (edges.length === connector.edges.length) kept.push(connector)
    else if (edges.length > 0) kept.push(connectorOf(connector.key, connector.sourceId, connector.targetId, edges))
  }
  return inDrawingOrder(kept)
}

/**
The collapsed folders' indicators with only what the switches show:

- violations: `disallowed-import` records while `disallowed` is shown, and
  `undefined-*` records while `unclassified` is; the worst status among the
  shown ones. With neither, no violation count and no status.
- files with no namespace: while `unclassified` is shown. A count of files,
  kept apart from the `undefined-*` records.

`allowed` has no effect: no indicator counts allowed imports. A folder left
with nothing to show is left out, as `collapsedFolderIndicators` leaves out
one with nothing to report.
*/
export function shownFolderIndicators(
  indicators: ReadonlyMap<string, FolderIndicators>,
  shown: ShownStatuses,
): Map<string, FolderIndicators> {
  const kept = new Map<string, FolderIndicators>()
  for (const [folderId, folder] of indicators) {
    const disallowed = shown.disallowed ? folder.violationCounts.disallowed : 0
    const unclassified = shown.unclassified ? folder.violationCounts.unclassified : 0
    const unclassifiedFiles = shown.unclassified ? folder.unclassifiedFiles : 0
    if (disallowed + unclassified + unclassifiedFiles === 0) continue
    let worstStatus: FolderIndicators['worstStatus']
    if (disallowed > 0) worstStatus = 'disallowed'
    else if (unclassified > 0) worstStatus = 'unclassified'
    kept.set(folderId, {
      violations: disallowed + unclassified,
      worstStatus,
      violationCounts: { disallowed, unclassified },
      unclassifiedFiles,
    })
  }
  return kept
}
