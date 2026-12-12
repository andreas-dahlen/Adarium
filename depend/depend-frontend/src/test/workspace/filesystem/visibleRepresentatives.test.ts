import { describe, expect, it } from 'vitest'
import { nodesOf } from '@test/analysisFixture.ts'
import { visibleRepresentatives } from '@workspace/filesystem/visibleRepresentatives.ts'

const nodes = nodesOf([
  'src/index.ts',
  'src/ui/Button.tsx',
  'src/ui/forms/Form.tsx',
  'src/domain/User.ts',
])

const representativesOf = (collapsed: string[]) =>
  Object.fromEntries(visibleRepresentatives(nodes, new Set(collapsed)))

describe('visibleRepresentatives', () => {
  it('maps every node to itself when nothing is collapsed', () => {
    const representatives = representativesOf([])
    for (const node of nodes) expect(representatives[node.id]).toBe(node.id)
    expect(Object.keys(representatives)).toHaveLength(nodes.length)
  })

  it("maps a collapsed folder's descendants to it, and the folder to itself", () => {
    expect(representativesOf(['src/ui'])).toEqual({
      '.': '.',
      src: 'src',
      'src/index.ts': 'src/index.ts',
      'src/ui': 'src/ui',
      'src/ui/Button.tsx': 'src/ui',
      'src/ui/forms': 'src/ui',
      'src/ui/forms/Form.tsx': 'src/ui',
      'src/domain': 'src/domain',
      'src/domain/User.ts': 'src/domain/User.ts',
    })
  })

  it('maps a collapsed folder inside a collapsed folder to the outermost', () => {
    const representatives = representativesOf(['src', 'src/ui'])
    expect(representatives['src/ui']).toBe('src')
    expect(representatives['src/ui/forms/Form.tsx']).toBe('src')
    expect(representatives['src/domain/User.ts']).toBe('src')
    expect(representatives.src).toBe('src')
  })

  it('collapses a folder inside an expanded one', () => {
    const representatives = representativesOf(['src/ui/forms'])
    expect(representatives['src/ui/forms/Form.tsx']).toBe('src/ui/forms')
    expect(representatives['src/ui/Button.tsx']).toBe('src/ui/Button.tsx')
  })

  it('ignores the root, files and ids that name nothing', () => {
    expect(representativesOf(['.', 'src/index.ts', 'src/gone'])).toEqual(representativesOf([]))
  })

  it('lets a node whose parent is missing stand for itself', () => {
    const orphan = nodesOf(['a/b.ts']).filter(node => node.id !== 'a')
    expect(visibleRepresentatives(orphan, new Set(['a'])).get('a/b.ts')).toBe('a/b.ts')
  })
})
