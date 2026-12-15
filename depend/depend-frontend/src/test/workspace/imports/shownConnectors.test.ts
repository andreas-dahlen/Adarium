import { describe, expect, it } from 'vitest'
import { analysisOf, edgesOf, nodesOf } from '@test/analysisFixture.ts'
import { dependencyConnectors } from '@workspace/imports/dependencyConnectors.ts'
import { shownConnectors } from '@workspace/imports/shownConnectors.ts'
import { ALL, without } from '@test/shownStatusesFixture.ts'
import { visibleRepresentatives } from '@workspace/filesystem/visibleRepresentatives.ts'

describe('shownConnectors', () => {
  // The example in docs/doc.architecture.md, *The visibility switches*: with src/ui
  // collapsed, one connector to User.ts holds 3 allowed imports and Form's
  // disallowed one.
  const tree = nodesOf(['src/ui/Button.tsx', 'src/ui/Form.tsx', 'src/ui/List.tsx', 'src/domain/User.ts'])
  const example = analysisOf(
    tree,
    edgesOf([
      ['src/ui/Button.tsx', 'src/domain/User.ts'],
      ['src/ui/Form.tsx', 'src/domain/User.ts'],
      ['src/ui/Button.tsx', 'src/domain/User.ts'],
      ['src/ui/List.tsx', 'src/domain/User.ts'],
    ]),
    [{ edgeId: 'e1', kind: 'disallowed-import' }],
  )
  const mixed = dependencyConnectors(example, visibleRepresentatives(tree, new Set(['src/ui'])))
  const pair = (file: string) => ({ sourceId: `src/ui/${file}`, targetId: 'src/domain/User.ts' })

  it('passes every connector through unchanged when all statuses are shown', () => {
    const shown = shownConnectors(mixed, ALL)
    expect(shown).toHaveLength(mixed.length)
    shown.forEach((connector, index) => expect(connector).toBe(mixed[index]))
  })

  it('keeps a mixed connector while its disallowed import is shown, narrowed to it', () => {
    const [connector, ...rest] = shownConnectors(mixed, without('allowed'))
    expect(rest).toEqual([])
    expect(connector.key).toBe(mixed[0].key)
    expect([connector.sourceId, connector.targetId]).toEqual(['src/ui', 'src/domain/User.ts'])
    expect(connector.status).toBe('disallowed')
    expect(connector.counts).toEqual({ allowed: 0, unclassified: 0, disallowed: 1 })
    expect(connector.edges.map(({ edge }) => edge.id)).toEqual(['e1'])
    expect(connector.pairs).toEqual([pair('Form.tsx')])
  })

  it('keeps a mixed connector while its allowed imports are shown, with their status', () => {
    const [connector, ...rest] = shownConnectors(mixed, without('disallowed'))
    expect(rest).toEqual([])
    expect(connector.status).toBe('allowed')
    expect(connector.counts).toEqual({ allowed: 3, unclassified: 0, disallowed: 0 })
    expect(connector.edges.map(({ edge }) => edge.id)).toEqual(['e0', 'e2', 'e3'])
    expect(connector.pairs).toEqual([pair('Button.tsx'), pair('List.tsx')])
  })

  it('leaves a connector out only when none of its imports is shown', () => {
    expect(shownConnectors(mixed, without('allowed', 'disallowed'))).toEqual([])
    expect(shownConnectors(mixed, without('unclassified'))).toEqual(mixed)
  })

  it('hides one status of three without touching the other two', () => {
    const analysis = analysisOf(
      nodesOf(['a.ts', 'b.ts']),
      edgesOf([['a.ts', 'b.ts'], ['a.ts', 'b.ts'], ['a.ts', 'b.ts']]),
      [
        { edgeId: 'e1', kind: 'undefined-source-namespace' },
        { edgeId: 'e2', kind: 'disallowed-import' },
      ],
    )
    const [connector] = shownConnectors(dependencyConnectors(analysis), without('unclassified'))
    expect(connector.edges.map(({ edge }) => edge.id)).toEqual(['e0', 'e2'])
    expect(connector.counts).toEqual({ allowed: 1, unclassified: 0, disallowed: 1 })
    expect(connector.status).toBe('disallowed')
  })

  it('puts a narrowed connector back in drawing order, under the same key', () => {
    const analysis = analysisOf(
      nodesOf(['a.ts', 'b.ts', 'c.ts']),
      edgesOf([['a.ts', 'b.ts'], ['a.ts', 'b.ts'], ['b.ts', 'c.ts']]),
      [
        { edgeId: 'e1', kind: 'disallowed-import' },
        { edgeId: 'e2', kind: 'undefined-both-namespaces' },
      ],
    )
    const full = dependencyConnectors(analysis)
    expect(full.map(c => [c.sourceId, c.status])).toEqual([['b.ts', 'unclassified'], ['a.ts', 'disallowed']])

    const shown = shownConnectors(full, without('disallowed'))
    expect(shown.map(c => [c.sourceId, c.status])).toEqual([['a.ts', 'allowed'], ['b.ts', 'unclassified']])
    expect(new Set(shown.map(c => c.key))).toEqual(new Set(full.map(c => c.key)))
  })
})
