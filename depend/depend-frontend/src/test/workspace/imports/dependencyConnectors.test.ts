import { describe, expect, it } from 'vitest'
import { analysisOf, edgesOf, nodesOf } from '@test/analysisFixture.ts'
import { dependencyConnectors } from '@workspace/imports/dependencyConnectors.ts'
import { visibleRepresentatives } from '@workspace/filesystem/visibleRepresentatives.ts'

const nodes = nodesOf(['a.ts', 'b.ts', 'c.ts'])

const summary = (connectors: ReturnType<typeof dependencyConnectors>) =>
  connectors.map(({ sourceId, targetId, status, edges }) => ({
    sourceId,
    targetId,
    status,
    edges: edges.map(({ edge }) => edge.id),
  }))

describe('dependencyConnectors without collapsing', () => {
  it('groups edges between the same files, keeping their order', () => {
    const analysis = analysisOf(nodes, edgesOf([['a.ts', 'b.ts'], ['a.ts', 'c.ts'], ['a.ts', 'b.ts']]))
    expect(summary(dependencyConnectors(analysis))).toEqual([
      { sourceId: 'a.ts', targetId: 'b.ts', status: 'allowed', edges: ['e0', 'e2'] },
      { sourceId: 'a.ts', targetId: 'c.ts', status: 'allowed', edges: ['e1'] },
    ])
  })

  it('leaves out unresolved edges', () => {
    const analysis = analysisOf(nodes, edgesOf([['a.ts', null], ['a.ts', 'b.ts']]))
    expect(summary(dependencyConnectors(analysis)).map(c => c.edges)).toEqual([['e1']])
  })

  it('takes the worst status among its edges', () => {
    const analysis = analysisOf(
      nodes,
      edgesOf([['a.ts', 'b.ts'], ['a.ts', 'b.ts'], ['a.ts', 'b.ts']]),
      [
        { edgeId: 'e1', kind: 'undefined-source-namespace' },
        { edgeId: 'e2', kind: 'disallowed-import' },
      ],
    )
    const [connector] = dependencyConnectors(analysis)
    expect(connector.status).toBe('disallowed')
    expect(connector.edges.map(({ status }) => status)).toEqual(['allowed', 'unclassified', 'disallowed'])
  })

  it('orders by status, allowed first, then by first edge', () => {
    const analysis = analysisOf(
      nodes,
      edgesOf([['a.ts', 'b.ts'], ['b.ts', 'c.ts'], ['c.ts', 'a.ts'], ['a.ts', 'c.ts']]),
      [
        { edgeId: 'e0', kind: 'disallowed-import' },
        { edgeId: 'e1', kind: 'undefined-both-namespaces' },
      ],
    )
    expect(summary(dependencyConnectors(analysis)).map(c => [c.sourceId, c.targetId, c.status])).toEqual([
      ['c.ts', 'a.ts', 'allowed'],
      ['a.ts', 'c.ts', 'allowed'],
      ['b.ts', 'c.ts', 'unclassified'],
      ['a.ts', 'b.ts', 'disallowed'],
    ])
  })

  it('keeps a self-import', () => {
    const analysis = analysisOf(nodes, edgesOf([['a.ts', 'a.ts']]))
    expect(summary(dependencyConnectors(analysis))).toEqual([
      { sourceId: 'a.ts', targetId: 'a.ts', status: 'allowed', edges: ['e0'] },
    ])
  })
})

describe('dependencyConnectors with collapsed folders', () => {
  // The example in docs/doc.architecture.md, *Collapsing folders*: Button imports User
  // twice, Form and List once each, and Form's import is disallowed.
  const tree = nodesOf([
    'src/index.ts',
    'src/ui/Button.tsx',
    'src/ui/Form.tsx',
    'src/ui/List.tsx',
    'src/domain/User.ts',
    'src/domain/Role.ts',
  ])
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
  const lifted = (analysis: typeof example, collapsed: string[]) =>
    dependencyConnectors(analysis, visibleRepresentatives(analysis.nodes, new Set(collapsed)))

  it('lifts imports from a collapsed folder into one connector that keeps its pairs', () => {
    const [connector, ...rest] = lifted(example, ['src/ui'])
    expect(rest).toEqual([])
    expect(connector.sourceId).toBe('src/ui')
    expect(connector.targetId).toBe('src/domain/User.ts')
    expect(connector.status).toBe('disallowed')
    expect(connector.counts).toEqual({ allowed: 3, unclassified: 0, disallowed: 1 })
    expect(connector.edges.map(({ edge }) => edge.id)).toEqual(['e0', 'e1', 'e2', 'e3'])
    expect(connector.pairs).toEqual([
      { sourceId: 'src/ui/Button.tsx', targetId: 'src/domain/User.ts' },
      { sourceId: 'src/ui/Form.tsx', targetId: 'src/domain/User.ts' },
      { sourceId: 'src/ui/List.tsx', targetId: 'src/domain/User.ts' },
    ])
  })

  it('gives the file-level connectors back when the folder is expanded', () => {
    const connectors = lifted(example, [])
    expect(connectors.map(c => [c.sourceId, c.edges.length, c.pairs.length])).toEqual([
      ['src/ui/Button.tsx', 2, 1],
      ['src/ui/List.tsx', 1, 1],
      ['src/ui/Form.tsx', 1, 1],
    ])
  })

  it('lifts both ends into different collapsed folders', () => {
    const [connector] = lifted(example, ['src/ui', 'src/domain'])
    expect([connector.sourceId, connector.targetId]).toEqual(['src/ui', 'src/domain'])
    expect(connector.pairs).toHaveLength(3)
  })

  it('leaves out imports within a collapsed folder, and keeps their data for expanding', () => {
    const analysis = analysisOf(tree, edgesOf([
      ['src/ui/Button.tsx', 'src/ui/Form.tsx'],
      ['src/ui/Form.tsx', 'src/domain/User.ts'],
    ]))
    expect(lifted(analysis, ['src']).length).toBe(0)
    expect(lifted(analysis, ['src/ui']).map(c => [c.sourceId, c.targetId])).toEqual([
      ['src/ui', 'src/domain/User.ts'],
    ])
    expect(lifted(analysis, [])).toHaveLength(2)
  })

  it("keeps a visible file's self-import and leaves out a hidden one's", () => {
    const analysis = analysisOf(tree, edgesOf([['src/ui/Form.tsx', 'src/ui/Form.tsx']]))
    expect(lifted(analysis, []).map(c => [c.sourceId, c.targetId])).toEqual([
      ['src/ui/Form.tsx', 'src/ui/Form.tsx'],
    ])
    expect(lifted(analysis, ['src/ui'])).toEqual([])
  })

  it('keeps the drawing order across lifted connectors', () => {
    const analysis = analysisOf(
      tree,
      edgesOf([
        ['src/ui/Button.tsx', 'src/domain/User.ts'],
        ['src/index.ts', 'src/ui/List.tsx'],
        ['src/domain/Role.ts', 'src/index.ts'],
      ]),
      [
        { edgeId: 'e0', kind: 'disallowed-import' },
        { edgeId: 'e1', kind: 'undefined-dependency-namespace' },
      ],
    )
    expect(lifted(analysis, ['src/ui', 'src/domain']).map(c => [c.sourceId, c.targetId, c.status])).toEqual([
      ['src/domain', 'src/index.ts', 'allowed'],
      ['src/index.ts', 'src/ui', 'unclassified'],
      ['src/ui', 'src/domain', 'disallowed'],
    ])
  })
})
