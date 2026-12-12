import { describe, expect, it } from 'vitest'
import { analysisOf, edgesOf, nodesOf } from '@test/analysisFixture.ts'
import { collapsedFolderIndicators } from '@workspace/filesystem/collapsedFolderIndicators.ts'
import { visibleRepresentatives } from '@workspace/filesystem/visibleRepresentatives.ts'

const tree = nodesOf(
  [
    'src/index.ts',
    'src/ui/Button.tsx',
    'src/ui/Form.tsx',
    'src/ui/forms/Field.tsx',
    'src/ui/Loose.tsx',
    'src/domain/User.ts',
  ],
  // No namespace in either slot. Loose.tsx imports nothing.
  ['src/ui/Loose.tsx', 'src/ui/forms/Field.tsx'],
)

const analysis = analysisOf(
  tree,
  edgesOf([
    ['src/ui/Button.tsx', 'src/domain/User.ts'], // e0 disallowed
    ['src/ui/Form.tsx', null], //                   e1 unresolved, unclassified
    ['src/ui/forms/Field.tsx', 'src/ui/Form.tsx'], // e2 unclassified, within src/ui
    ['src/index.ts', 'src/ui/Button.tsx'], //       e3 disallowed, into src/ui from outside
    ['src/ui/Form.tsx', 'src/domain/User.ts'], //   e4 allowed
  ]),
  [
    { edgeId: 'e0', kind: 'disallowed-import' },
    { edgeId: 'e1', kind: 'undefined-dependency-namespace' },
    { edgeId: 'e2', kind: 'undefined-source-namespace' },
    { edgeId: 'e3', kind: 'disallowed-import' },
  ],
)

const indicatorsOf = (collapsed: string[], subject = analysis) => {
  const representatives = visibleRepresentatives(subject.nodes, new Set(collapsed))
  return Object.fromEntries(collapsedFolderIndicators(subject, representatives))
}

describe('collapsedFolderIndicators', () => {
  it("counts its hidden files' violations, unresolved ones included, and its files with no namespace", () => {
    expect(indicatorsOf(['src/ui'])).toEqual({
      'src/ui': {
        violations: 3,
        worstStatus: 'disallowed',
        violationCounts: { disallowed: 1, unclassified: 2 },
        unclassifiedFiles: 2,
      },
    })
  })

  it("doesn't count an import into the folder from outside", () => {
    // e3 comes from src/index.ts, which is visible.
    expect(indicatorsOf(['src/ui'])['src/ui'].violations).toBe(3)
    expect(indicatorsOf(['src'])).toEqual({
      src: {
        violations: 4,
        worstStatus: 'disallowed',
        violationCounts: { disallowed: 2, unclassified: 2 },
        unclassifiedFiles: 2,
      },
    })
  })

  it('counts violation records, not distinct edges', () => {
    const twice = analysisOf(tree, edgesOf([['src/ui/Button.tsx', 'src/domain/User.ts']]), [
      { edgeId: 'e0', kind: 'disallowed-import' },
      { edgeId: 'e0', kind: 'disallowed-import' },
    ])
    expect(indicatorsOf(['src/ui'], twice)['src/ui'].violations).toBe(2)
  })

  it('keeps the two counts apart', () => {
    // forms/ holds one unclassified file and one violation from it.
    expect(indicatorsOf(['src/ui/forms'])).toEqual({
      'src/ui/forms': {
        violations: 1,
        worstStatus: 'unclassified',
        violationCounts: { disallowed: 0, unclassified: 1 },
        unclassifiedFiles: 1,
      },
    })
    const noImports = analysisOf(tree, [])
    expect(indicatorsOf(['src/ui'], noImports)).toEqual({
      'src/ui': {
        violations: 0,
        worstStatus: undefined,
        violationCounts: { disallowed: 0, unclassified: 0 },
        unclassifiedFiles: 2,
      },
    })
  })

  it('counts at the outermost collapsed folder', () => {
    expect(Object.keys(indicatorsOf(['src/ui', 'src/ui/forms']))).toEqual(['src/ui'])
  })

  it('reports nothing for expanded folders, or a collapsed folder with nothing to report', () => {
    expect(indicatorsOf([])).toEqual({})
    expect(indicatorsOf(['src/domain'])).toEqual({})
  })
})
