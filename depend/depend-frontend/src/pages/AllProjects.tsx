import { Errored, For, Loading, Show, createMemo } from 'solid-js'
import { getProjects } from '@api/getProjects.ts'
import { toProject } from '@stores/pageNavigation.ts'
import type { ProjectSummary } from '@generated/ProjectSummary.ts'

export default function AllProjects() {
  return (
    <main>
      <Errored
        fallback={(error, reset) => (
          <p>
            Could not load projects: {String(error())}{' '}
            <button onClick={reset}>Retry</button>
          </p>
        )}
      >
        <Loading fallback={<p>Loading projects…</p>}>
          <ProjectList />
        </Loading>
      </Errored>
    </main>
  )
}

function ProjectList() {
  const projects = createMemo(() => getProjects())
  const roots = createMemo(() =>
    projects().filter(project => project.parentId === null)
  )
  return (
    <ul>
      <For each={roots()} fallback={<li>No depend.json found under the server's directory.</li>}>
        {(project) => (
          <ProjectTree project={project} projects={projects()} />
        )}
      </For>
    </ul>
  )
}

function ProjectTree(props: {
  project: ProjectSummary
  projects: ProjectSummary[]
}) {
  const children = createMemo(() =>
    props.projects.filter(project => project.parentId === props.project.id)
  )
  return (
    <li>
      <button
        class="project-button"
        onClick={() => toProject(props.project.id)}>
        {props.project.name}
      </button>
      <Show when={children().length > 0}>
        <ul>
          <For each={children()}>
            {(child) => (
              <ProjectTree project={child} projects={props.projects} />
            )}
          </For>
        </ul>
      </Show>
    </li>
  )
}