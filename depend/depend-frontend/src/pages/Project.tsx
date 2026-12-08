import { createMemo, Errored, For, Loading, Show } from 'solid-js'
import { getPage, toAllProjects } from '../pageNavigation.ts'
import { getAnalysis } from '../api/getAnalysis.ts'
import { NodeTree } from '../nodeDisplay/TreeNode.tsx'

export default function ProjectAnalysis() {
  const page = () => {
    const current = getPage()
    return current.name === 'project' ? current : undefined
  }

  return (
    <>
      <button onClick={() => toAllProjects()}>back</button>
      <Errored
        fallback={(error, reset) => (
          <p>
            Could not load the analysis: {String(error())}{' '}
            <button onClick={reset}>Retry</button>
          </p>
        )}
      >
        <Loading fallback={<p>Loading analysis…</p>}>
          <Show when={page()}>
            {(project) => <Project projectId={project().id} />}
          </Show>
        </Loading>
      </Errored>
    </>
  )
}

function Project(props: { projectId: string }) {
  const result = createMemo(() => getAnalysis(props.projectId))
  const analysis = createMemo(() => {
    const current = result()
    return current.status === 'ok' ? current : undefined
  })
  const failure = createMemo(() => {
    const current = result()
    return current.status === 'failed' ? current : undefined
  })

  return (
    <>
      <Show when={failure()}>
        {(failed) => <p>This project can't be analysed: {failed().error}</p>}
      </Show>

      <Show when={analysis()}>
        {(ok) => (
          <ul>
            <For each={ok().nodes.filter(node => node.parentId === null)}>
              {(node) => <NodeTree node={node} nodes={ok().nodes} />}
            </For>
          </ul>
        )}
      </Show>
    </>
  )
}