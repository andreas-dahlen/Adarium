import { describe, expect, it } from 'vitest'
import type { FolderIndicators } from '@workspace/filesystem/collapsedFolderIndicators.ts'
import type { ShownStatuses } from '@workspace/dependencyStatus.ts'
import { shownFolderIndicators } from '@workspace/filesystem/shownFolderIndicators.ts'
import { ALL, without } from '@test/shownStatusesFixture.ts'

describe('shownFolderIndicators', () => {
  const both: FolderIndicators = {
    violations: 3,
    worstStatus: 'disallowed',
    violationCounts: { disallowed: 1, unclassified: 2 },
    unclassifiedFiles: 2,
  }
  const filesOnly: FolderIndicators = {
    violations: 0,
    worstStatus: undefined,
    violationCounts: { disallowed: 0, unclassified: 0 },
    unclassifiedFiles: 1,
  }
  const indicators = new Map([['src/ui', both], ['src/lib', filesOnly]])
  const shownWith = (shown: ShownStatuses) => Object.fromEntries(shownFolderIndicators(indicators, shown))

  it('combines both kinds of violation, with the worst status, when both are shown', () => {
    expect(shownWith(ALL)).toEqual({ 'src/ui': both, 'src/lib': filesOnly })
  })

  it('counts only undefined-* records while disallowed imports are hidden', () => {
    expect(shownWith(without('disallowed'))['src/ui']).toEqual({
      violations: 2,
      worstStatus: 'unclassified',
      violationCounts: { disallowed: 0, unclassified: 2 },
      unclassifiedFiles: 2,
    })
  })

  it('counts only disallowed-import records, and no files with no namespace, while unclassified is hidden', () => {
    expect(shownWith(without('unclassified'))).toEqual({
      'src/ui': {
        violations: 1,
        worstStatus: 'disallowed',
        violationCounts: { disallowed: 1, unclassified: 0 },
        unclassifiedFiles: 0,
      },
    })
  })

  it('shows no violations or status when both kinds are hidden, and leaves out a folder with nothing left', () => {
    expect(shownWith(without('disallowed', 'unclassified'))).toEqual({})
  })

  it('shows files with no namespace by the unclassified switch alone', () => {
    expect(shownWith(without('disallowed'))['src/lib']).toEqual(filesOnly)
    expect(shownWith(without('unclassified'))['src/lib']).toBeUndefined()
  })

  it('is unaffected by the allowed switch', () => {
    expect(shownWith(without('allowed'))).toEqual(shownWith(ALL))
  })
})
