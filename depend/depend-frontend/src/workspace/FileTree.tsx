import { createMemo, For, Show } from 'solid-js'
import type { JSX } from '@solidjs/web'
import type { TreeNode } from '@generated/TreeNode.ts'
import css from './FileTree.module.css'
import type { Analysis } from '@generated/Analysis.ts'
import { DependencyLayer } from './imports/DependencyLayer.tsx'
import { dependencyConnectors } from './imports/dependencyConnectors.ts'
import { type Box, measureBox } from './layout/measureBox.ts'
import { observeLayout } from './layout/observeLayout.ts'
import { visibleRepresentatives } from './filesystem/visibleRepresentatives.ts'
import { collapsedFolderIndicators, type FolderIndicators } from './filesystem/collapsedFolderIndicators.ts'
import { projectWorkspace, setFolderCollapsed } from '@stores/projectWorkspace.ts'
import type { ShownStatuses } from './dependencyStatus.ts'
import { shownConnectors } from './imports/shownConnectors.ts'
import { shownFolderIndicators } from './filesystem/shownFolderIndicators.ts'
import { type MeasuredGroup, routeConnectors } from './filesystem/routeConnectors.ts'
import { FolderBadges } from './filesystem/FolderBadges.tsx'

/*
Prototype of a responsive top-down tree ("model C").

- Layout is CSS only: every sibling group is a wrapping flex row, so the
  browser decides, group by group, how many children fit side by side.
- Connectors are drawn afterwards: `measureGroups` reads where the boxes
  landed, `routeConnectors` (filesystem/routeConnectors.ts) turns that into
  one SVG path, and `connectTree` decides when to do it.
- The nested <ul>/<li> stays the semantic tree; the SVG is decoration.
- The dependency connectors are a separate layer
  (imports/DependencyLayer.tsx) over the same coordinates. They find each box
  by its `data-node-id`.
- Folders collapse (docs/doc.architecture.md, *Collapsing folders*). The collapsed
  ids live in the project workspace store. A collapsed folder's subtree isn't
  rendered; imports to and from it are lifted to the folder
  (`visibleRepresentatives`, `dependencyConnectors`), and the folder shows
  what it hides (`collapsedFolderIndicators`, drawn by `FolderBadges`). The
  control, outline and counts are provisional, until the interaction design.
- The visibility switches (project workspace store) filter the derived
  connectors and indicators just before they are drawn (`shownConnectors`,
  `shownFolderIndicators`).
  The derivations always produce everything.
*/

type ChildrenOf = Map<string | null, TreeNode[]>

/** A project's nodes drawn as a tree, starting from its root, with its
dependency connectors over it while `showDependencies` is set. */
export function FileTree(props: { projectId: string; analysis: Analysis; showDependencies: boolean }) {
  const childrenOf = createMemo(() => groupByParent(props.analysis.nodes))
  const collapsed = createMemo(
    () => new Set(Object.keys(projectWorkspace(props.projectId).collapsedFolders)),
  )
  const representatives = createMemo(() => visibleRepresentatives(props.analysis.nodes, collapsed()))
  const connectors = createMemo(() => dependencyConnectors(props.analysis, representatives()))
  const indicators = createMemo(() => collapsedFolderIndicators(props.analysis, representatives()))
  const shownStatuses = createMemo((): ShownStatuses => {
    const workspace = projectWorkspace(props.projectId)
    return {
      disallowed: workspace.showDisallowed,
      unclassified: workspace.showUnclassified,
      allowed: workspace.showAllowed,
    }
  })
  const visibleConnectors = createMemo(() => shownConnectors(connectors(), shownStatuses()))
  const visibleIndicators = createMemo(() => shownFolderIndicators(indicators(), shownStatuses()))

  // Collapsing changes which groups exist without always changing the
  // tree's size, so the wires are redrawn on the collapsed set as well.
  return (
    <div class={css.tree} ref={connectTree(() => [props.analysis.nodes, collapsed()])}>
      <svg class={css.wires} aria-hidden="true">
        <path class={css.wire} />
      </svg>
      <ul class={css.level}>
        <For each={childrenOf().get(null) ?? []}>
          {(node) => (
            <NodeTree
              node={node}
              childrenOf={childrenOf()}
              projectId={props.projectId}
              indicators={visibleIndicators()}
            />
          )}
        </For>
      </ul>
      <Show when={props.showDependencies}>
        <DependencyLayer connectors={visibleConnectors()} />
      </Show>
    </div>
  )
}

/** One node's box, with its children in a wrapping group below it, unless
the node is a collapsed folder. */
function NodeTree(props: {
  node: TreeNode
  childrenOf: ChildrenOf
  projectId: string
  indicators: ReadonlyMap<string, FolderIndicators>
}) {
  const children = () => props.childrenOf.get(props.node.id) ?? []
  // Any folder but the root, and only one with something to hide.
  const canCollapse = () =>
    props.node.kind === 'folder' && props.node.parentId !== null && children().length > 0
  // Read per key, so toggling one folder updates only its own box.
  const isCollapsed = () =>
    canCollapse() && projectWorkspace(props.projectId).collapsedFolders[props.node.id] === true
  const shown = () => (isCollapsed() ? props.indicators.get(props.node.id) : undefined)

  return (
    <li class={css.node}>
      <span
        class={[css.box, { [css.root]: props.node.parentId === null }]}
        data-kind={props.node.kind}
        data-node-id={props.node.id}
        data-collapsed={isCollapsed() ? '' : undefined}
        data-worst-status={shown()?.worstStatus}
      >
        <Show when={canCollapse()}>
          <button
            type="button"
            class={css.toggle}
            aria-expanded={isCollapsed() ? 'false' : 'true'}
            aria-label={`${isCollapsed() ? 'Expand' : 'Collapse'} ${props.node.name}`}
            onClick={() => setFolderCollapsed(props.projectId, props.node.id, !isCollapsed())}
          >
            {isCollapsed() ? '▸' : '▾'}
          </button>
        </Show>
        {breakable(props.node.name)}
        <Show when={shown()}>
          {indicators => <FolderBadges indicators={indicators()} />}
        </Show>
      </span>
      <Show when={children().length > 0 && !isCollapsed()}>
        <ul class={css.group}>
          <For each={children()}>
            {(child) => (
              <NodeTree
                node={child}
                childrenOf={props.childrenOf}
                projectId={props.projectId}
                indicators={props.indicators}
              />
            )}
          </For>
        </ul>
      </Show>
    </li>
  )
}

/** A name with <wbr> where a long one may wrap: between camelCase words and
before `.`, `-` and `_`. Unlike inserted characters, these don't change the
text a user copies. */
function breakable(name: string): JSX.Element {
  const [first, ...rest] = name.split(/(?<=[a-z0-9])(?=[A-Z])|(?=[._-])/)
  return rest.reduce<JSX.Element>((text, part) => <>{text}<wbr />{part}</>, first)
}

/**
Each node's children, built once per nodes list so rendering a node doesn't
scan the whole list. Files come first, then folders and projects, each in
the API's order: small boxes fill the first rows, where the trunk can pass
between them, and the wide subtrees come last, where nothing has to get
past them.
*/
function groupByParent(nodes: TreeNode[]): ChildrenOf {
  const childrenOf: ChildrenOf = new Map()
  for (const node of nodes) {
    const siblings = childrenOf.get(node.parentId)
    if (siblings) siblings.push(node)
    else childrenOf.set(node.parentId, [node])
  }
  const rank = (node: TreeNode) => (node.kind === 'file' ? 0 : 1)
  for (const siblings of childrenOf.values()) siblings.sort((a, b) => rank(a) - rank(b))
  return childrenOf
}

/*
Draws the filesystem connectors whenever the tree's layout or its `inputs`
change (`observeLayout` says when): the nodes, and which folders are
collapsed. Only that they changed matters; what is drawn is measured from
the DOM, relative to the wires' SVG, the surface the path is drawn in
(`measureBox`). The SVG is absolutely positioned and never changes the tree's
size, so drawing can't trigger the observer again.
*/
function connectTree(inputs: () => unknown): (tree: HTMLElement) => void {
  let drawn = ''

  return observeLayout<HTMLElement>(inputs, tree => {
    const path = tree.querySelector<SVGPathElement>(`.${css.wire}`)
    const surface = path?.ownerSVGElement
    if (!path || !surface) return

    const d = routeConnectors(measureGroups(tree, surface.getBoundingClientRect()))
    if (d === drawn) return
    path.setAttribute('d', d)
    drawn = d
  })
}

/**
Reads every group's geometry in one pass, relative to `origin`
(`measureBox`), so the browser lays out at most once; nothing is written
until routing is done.
*/
function measureGroups(tree: HTMLElement, origin: DOMRectReadOnly): MeasuredGroup[] {
  const relative = (element: Element): Box => measureBox(element, origin)

  const groups = tree.querySelectorAll(`.${css.group}`)
  // Every group has the same column gap; read the computed value ("24px") once.
  const gap = groups.length > 0
    ? Number(getComputedStyle(groups[0]).columnGap.replace('px', '')) || 0
    : 0

  // Groups come in document order, so a group's parent group (the <ul>
  // around its <li>) has its depth already.
  const depths = new Map<Element | null, number>()
  const measured: MeasuredGroup[] = []
  for (const group of groups) {
    const parentBox = group.previousElementSibling
    if (!parentBox) continue
    const depth = (depths.get(group.parentElement?.parentElement ?? null) ?? -1) + 1
    depths.set(group, depth)
    measured.push({
      parent: relative(parentBox),
      children: Array.from(group.children, relative),
      gap,
      depth,
    })
  }
  return measured
}
