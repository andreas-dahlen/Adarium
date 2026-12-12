import { connectorOf, type DependencyConnector, inDrawingOrder } from './dependencyConnectors.ts'
import type { ShownStatuses } from '@workspace/dependencyStatus.ts'

/*
What the visibility switches let through of the dependency connectors. Pure,
and applied after the derivation: `dependencyConnectors` always derives
everything, and this filter chooses what is drawn. Nothing here changes the
analysis or the full derived data.

A connector is filtered by its imports, never by its status, which is only
the worst of them: a connector holding allowed and disallowed imports stays
while either kind is shown, narrowed to the imports that are.
*/

/**
The connectors with only the imports whose status is shown. A connector with
all its imports shown is passed through unchanged; one with some is rebuilt
from them, under the same key, so its status, counts and pairs describe what
is drawn; one with none is left out. Returned in drawing order, since
narrowing can lower a connector's status.
*/
export function shownConnectors(
  connectors: readonly DependencyConnector[],
  shown: ShownStatuses,
): DependencyConnector[] {
  const kept: DependencyConnector[] = []
  for (const connector of connectors) {
    const edges = connector.edges.filter(({ status }) => shown[status])
    if (edges.length === connector.edges.length) kept.push(connector)
    else if (edges.length > 0) kept.push(connectorOf(connector.key, connector.sourceId, connector.targetId, edges))
  }
  return inDrawingOrder(kept)
}
