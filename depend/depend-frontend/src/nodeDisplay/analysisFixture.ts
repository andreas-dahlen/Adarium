import type { Analysis } from '../types/api/generated/Analysis.ts'
import type { DependencyEdge } from '../types/api/generated/DependencyEdge.ts'
import type { NamespaceMembership } from '../types/api/generated/NamespaceMembership.ts'
import type { TreeNode } from '../types/api/generated/TreeNode.ts'
import type { Violation } from '../types/api/generated/Violation.ts'

/*
Builders for small analyses in the tests of the pure derivations. Only the
fields the derivations read are meaningful; locations and excerpts are
placeholders.
*/

/** Nodes from paths, parent first, as the contract lists them. A path
ending in `/` is a folder; its parents are created as folders on the way. */
export function nodesOf(
  paths: readonly string[],
  unclassified: readonly string[] = [],
): TreeNode[] {
  const nodes: TreeNode[] = [{ kind: 'folder', id: '.', name: '.', parentId: null, namespace: null }]
  const seen = new Set(['.'])
  const membership = (id: string): NamespaceMembership | null =>
    unclassified.includes(id) ? null : { file: id, folder: null }

  for (const path of paths) {
    const isFolder = path.endsWith('/')
    const parts = path.replace(/\/$/, '').split('/')
    let parentId = '.'
    parts.forEach((name, index) => {
      const id = parts.slice(0, index + 1).join('/')
      const isLast = index === parts.length - 1
      if (!seen.has(id)) {
        seen.add(id)
        nodes.push(
          isLast && !isFolder
            ? { kind: 'file', id, name, parentId, namespaces: membership(id) }
            : { kind: 'folder', id, name, parentId, namespace: null },
        )
      }
      parentId = id
    })
  }
  return nodes
}

/** An edge; ids are numbered in the order edges are built, as `e0`, `e1`… */
export function edgesOf(pairs: ReadonlyArray<readonly [string, string | null]>): DependencyEdge[] {
  return pairs.map(([sourceId, targetId], index) => ({
    id: `e${index}`,
    sourceId,
    targetId,
    specifier: targetId ?? 'missing',
    location: { start: { line: index + 1, column: 0 }, end: { line: index + 1, column: 1 } },
    excerpt: { before: null, line: '', after: null },
  }))
}

export function analysisOf(
  nodes: TreeNode[],
  edges: DependencyEdge[],
  violations: Violation[] = [],
): Analysis {
  return { projectId: 'fixture', nodes, edges, violations, scopeWarnings: [], specifierWarnings: [] }
}
