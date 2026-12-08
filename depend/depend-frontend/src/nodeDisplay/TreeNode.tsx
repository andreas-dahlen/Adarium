import { createMemo, For, Show } from 'solid-js';
import type { TreeNode } from '../types/api/generated/TreeNode.ts';
import css from './TreeNode.module.css'
import clsx from 'clsx'

export function NodeTree(props: { node: TreeNode; nodes: TreeNode[] }) {
  const children = createMemo(() =>
    props.nodes.filter(node => node.parentId === props.node.id)
  )
  console.log(props)

  return (
    <li class={clsx(
      props.node.parentId === null && css.projectOwner,
      props.node.kind === 'folder' && css.folderNode,
      props.node.kind === 'file' && css.fileNode,
      props.node.kind === 'project' && css.projectNode,
    )}>
      {props.node.name}
      <Show when={children().length > 0}>
        <ul>
          <For each={children()}>
            {(child) => <NodeTree node={child} nodes={props.nodes} />}
          </For>
        </ul>
      </Show>
    </li>
  )
}