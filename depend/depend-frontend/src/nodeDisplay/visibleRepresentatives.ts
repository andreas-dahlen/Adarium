import type { TreeNode } from '../types/api/generated/TreeNode.ts'

/**
For every node, the node that stands for it on screen: the node itself while
it is visible, otherwise its nearest visible ancestor. That ancestor is the
outermost collapsed folder above it, because a hidden node goes to its
parent's representative, and a hidden parent to its own, until a visible node
is reached.

Pure: it uses only `parentId` and the collapsed ids, and assumes nothing
about which nodes are drawn or have connectors.

- Only folders with a parent count as collapsed: the root `"."`, files,
  project nodes and ids that name nothing are ignored.
- The contract lists nodes parent first, so one pass is enough. A node whose
  parent hasn't been seen (which the contract rules out) stands for itself.
*/
export function visibleRepresentatives(
  nodes: readonly TreeNode[],
  collapsed: ReadonlySet<string>,
): Map<string, string> {
  const representatives = new Map<string, string>()
  const collapsedFolders = new Set<string>()

  for (const node of nodes) {
    if (node.kind === 'folder' && node.parentId !== null && collapsed.has(node.id)) {
      collapsedFolders.add(node.id)
    }

    const parentId = node.parentId
    const parentRepresentative = parentId === null ? undefined : representatives.get(parentId)
    if (parentId === null || parentRepresentative === undefined) {
      representatives.set(node.id, node.id)
    } else if (parentRepresentative !== parentId) {
      // The parent is hidden: whatever stands for it stands for this node too.
      representatives.set(node.id, parentRepresentative)
    } else if (collapsedFolders.has(parentId)) {
      representatives.set(node.id, parentId)
    } else {
      representatives.set(node.id, node.id)
    }
  }
  return representatives
}
