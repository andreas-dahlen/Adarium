import { createProjection, createSignal, createUniqueId, For, Show } from 'solid-js'
import type { DependencyConnector } from './dependencyConnectors.ts'
import type { DependencyStatus } from '@workspace/dependencyStatus.ts'
import { type ConnectorGeometry, routeDependencies } from './routeDependencies.ts'
import { type Box, measureBox } from '@workspace/layout/measureBox.ts'
import { observeLayout } from '@workspace/layout/observeLayout.ts'
import css from './DependencyLayer.module.css'

/*
The dependency connectors, drawn over a FileTree.

The layer is an absolutely positioned SVG inside the tree's container, so it
shares the tree's coordinates. It finds the boxes to connect by their
`data-node-id` attribute (a node id), measures them, and routes the
connectors with `routeDependencies`. It shares nothing with the filesystem
connectors but the redraw lifecycle (`observeLayout`) and the way a box is
measured (`measureBox`). A connector's ends are
the visible nodes its imports were lifted to: files, or collapsed folders.
Which nodes those are is decided in `dependencyConnectors`, never here.

Each connector is its own <g>: its path, with the arrowhead of its status,
and a count when it stands for several imports. Drawing order is the
connectors' order, so the more severe ones lie on top.

The pointer goes to a second group, the hit surface, drawn after the
picture from the same geometry: one wide, invisible stroke per connector, in
the same order, so where hit strokes overlap the more severe connector takes
the pointer too. The visible paths never take the pointer; the hit strokes
opt back in. Away from them, the pointer reaches the boxes underneath.

Spike (docs/doc.architecture.md, *Pointing at a connector*): the only behaviour is hover feedback, held in local
state for as long as the pointer is over a connector. What a hit selects,
and keyboard or screen-reader access, belong to the interaction design.
*/

const STATUSES: readonly DependencyStatus[] = ['allowed', 'unclassified', 'disallowed']

export function DependencyLayer(props: { connectors: readonly DependencyConnector[] }) {
  const markerPrefix = createUniqueId()
  const marker = (status: DependencyStatus) => `${markerPrefix}-${status}`

  const [geometry, setGeometry] = createSignal<ReadonlyMap<string, ConnectorGeometry>>(
    new Map(),
    { equals: isSameGeometry },
  )

  // The hovered connector's key. Transient pointer feedback, not workspace state.
  const [hovered, setHovered] = createSignal<string | undefined>(undefined)
  // The same, keyed by connector: each connector reads only its own key, so
  // a hover change updates the two connectors it flips, not all of them.
  const isHovered = createProjection<Record<string, true>>(draft => {
    const key = hovered()
    for (const other of Object.keys(draft)) if (other !== key) delete draft[other]
    if (key !== undefined) draft[key] = true
  }, {})

  const draw = (svg: SVGSVGElement) => {
    const connectors = props.connectors
    const boxes = measureBoxes(svg, endpointIds(connectors))
    setGeometry(routeDependencies(connectors, boxes))
  }

  return (
    <svg
      class={css.layer}
      aria-hidden="true"
      ref={observeLayout<SVGSVGElement>(() => props.connectors, draw)}
    >
      <defs>
        <For each={STATUSES}>
          {status => (
            <marker
              id={marker(status)}
              class={css.arrow}
              data-status={status}
              viewBox="0 0 10 10"
              refX={status === 'unclassified' ? 9 : 10}
              refY="5"
              markerUnits="userSpaceOnUse"
              markerWidth="10"
              markerHeight="10"
              orient="auto"
            >
              {/* One size for every status, so a thin line still gets a
                  readable head. Unclassified gets an open head: a second cue
                  besides colour. */}
              <path d={status === 'unclassified' ? 'M1 1L9 5L1 9' : 'M0 0L10 5L0 10z'} />
            </marker>
          )}
        </For>
      </defs>
      <g>
        <For each={props.connectors}>
          {connector => (
            <Show when={geometry().get(connector.key)}>
              {placed => (
                <g
                  class={[css.connector, { [css.hovered]: isHovered[connector.key] === true }]}
                  data-status={connector.status}
                >
                  <path
                    class={css.line}
                    d={placed().d}
                    marker-end={`url(#${marker(connector.status)})`}
                  />
                  <Show when={connector.edges.length > 1}>
                    <text class={css.count} x={placed().label.x} y={placed().label.y}>
                      ×{connector.edges.length}
                    </text>
                  </Show>
                </g>
              )}
            </Show>
          )}
        </For>
      </g>
      <g class={css.hits}>
        <For each={props.connectors}>
          {connector => (
            <Show when={geometry().get(connector.key)}>
              {placed => (
                <path
                  class={css.hit}
                  d={placed().d}
                  onPointerEnter={() => setHovered(connector.key)}
                  onPointerLeave={() => setHovered(key => (key === connector.key ? undefined : key))}
                />
              )}
            </Show>
          )}
        </For>
      </g>
    </svg>
  )
}

/** Every node a connector starts or ends at. */
function endpointIds(connectors: readonly DependencyConnector[]): Set<string> {
  const ids = new Set<string>()
  for (const { sourceId, targetId } of connectors) {
    ids.add(sourceId)
    ids.add(targetId)
  }
  return ids
}

/**
The boxes of the wanted nodes, relative to the layer (which covers the
tree). A node without a box, or with one that isn't laid out
(`display: none`), is left out, and so are its connectors. The selector is
fixed: ids are read from the attribute, never written into a selector.
*/
function measureBoxes(svg: SVGSVGElement, wanted: ReadonlySet<string>): Map<string, Box> {
  const boxes = new Map<string, Box>()
  const container = svg.parentElement
  if (!container || wanted.size === 0) return boxes

  const origin = svg.getBoundingClientRect()
  for (const element of container.querySelectorAll<HTMLElement>('[data-node-id]')) {
    const id = element.dataset.nodeId
    if (id === undefined || !wanted.has(id)) continue
    const box = measureBox(element, origin)
    // No width and no height: not laid out.
    if (box.right === box.left && box.bottom === box.top) continue
    boxes.set(id, box)
  }
  return boxes
}

/** Same paths for the same connectors: a redraw that moved nothing writes
nothing. A label is placed from the same points as its path. */
function isSameGeometry(
  a: ReadonlyMap<string, ConnectorGeometry>,
  b: ReadonlyMap<string, ConnectorGeometry>,
): boolean {
  if (a.size !== b.size) return false
  for (const [key, placed] of a) if (b.get(key)?.d !== placed.d) return false
  return true
}
