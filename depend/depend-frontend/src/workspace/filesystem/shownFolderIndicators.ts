import type { FolderIndicators } from './collapsedFolderIndicators.ts'
import type { ShownStatuses } from '@workspace/dependencyStatus.ts'

/*
What the visibility switches let through of the collapsed folders'
indicators. Pure, and applied after the derivation: `collapsedFolderIndicators`
always derives everything, and this filter chooses what is drawn. Nothing
here changes the analysis or the full derived data.
*/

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
