import { createMemo, Errored, Loading, Show } from 'solid-js'
import { getPage, toAllProjects } from '../stores/pageNavigation.ts'
import {
  projectWorkspace,
  setAllStatusesShown,
  setShowAllowed,
  setShowDependencies,
  setShowDisallowed,
  setShowUnclassified,
} from '../stores/projectWorkspace.ts'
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
  const workspace = () => projectWorkspace(props.projectId)
  const showDependencies = () => workspace().showDependencies
  const areAllShown = () => workspace().showDisallowed && workspace().showUnclassified && workspace().showAllowed
  const areNoneShown = () => !workspace().showDisallowed && !workspace().showUnclassified && !workspace().showAllowed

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
            {/* Which kinds of import and folder indicator are shown.
                Provisional, until the interaction design. */}
            <fieldset>
              <legend>Show</legend>
              <label>
                <input
                  type="checkbox"
                  checked={workspace().showDisallowed}
                  onChange={event => setShowDisallowed(props.projectId, event.currentTarget.checked)}
                />{' '}
                Disallowed imports
              </label>{' '}
              <label>
                <input
                  type="checkbox"
                  checked={workspace().showUnclassified}
                  onChange={event => setShowUnclassified(props.projectId, event.currentTarget.checked)}
                />{' '}
                Unclassified (no namespace)
              </label>{' '}
              <label>
                <input
                  type="checkbox"
                  checked={workspace().showAllowed}
                  onChange={event => setShowAllowed(props.projectId, event.currentTarget.checked)}
                />{' '}
                Allowed imports
              </label>{' '}
              <button type="button" disabled={areAllShown()} onClick={() => setAllStatusesShown(props.projectId, true)}>
                Enable all
              </button>{' '}
              <button type="button" disabled={areNoneShown()} onClick={() => setAllStatusesShown(props.projectId, false)}>
                Disable all
              </button>
            </fieldset>
            <FileTree projectId={props.projectId} analysis={ok()} showDependencies={showDependencies()} />
          </>
        )}
      </Show>
    </>
  )
}