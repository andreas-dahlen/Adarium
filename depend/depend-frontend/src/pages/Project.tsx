import { createMemo, Errored, Loading, Show } from 'solid-js'
import { getPage, toAllProjects } from '../stores/pageNavigation.ts'
import { projectWorkspace, setShowDependencies } from '../stores/projectWorkspace.ts'
import { getAnalysis } from '../api/getAnalysis.ts'
import { FileTree } from '../nodeDisplay/TreeNode.tsx'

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
  const showDependencies = () => projectWorkspace(props.projectId).showDependencies

  return (
    <>
      <Show when={failure()}>
        {(failed) => <p>This project can't be analysed: {failed().error}</p>}
      </Show>

      <Show when={analysis()}>
        {(ok) => (
          <>
            <label>
              <input
                type="checkbox"
                checked={showDependencies()}
                onChange={event => setShowDependencies(props.projectId, event.currentTarget.checked)}
              />{' '}
              Show dependencies
            </label>
            <FileTree analysis={ok()} showDependencies={showDependencies()} />
          </>
        )}
      </Show>
    </>
  )
}