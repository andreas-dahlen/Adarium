import { Errored, For, Loading, Show, createMemo } from 'solid-js'
import { getProjects, type ProjectList, type ProjectSummary } from '@api/getProjects.ts'
import './App.css'
import { toProject } from './pageNavigation.ts'

export default function AllProjects() {
  return (
    <main>
      <h1>depend</h1>
      <h2>Projects</h2>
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
  // An async memo: pending until the fetch lands, so <Loading> shows its
  // fallback meanwhile; a rejection goes to <Errored>.
  const projects = createMemo(() => getProjects())

  const roots = createMemo(() =>
    projects().filter(project => project.parentId === null)
  )

  return (
    <ul>
      <For each={roots()} fallback={<li>No depend.json found under --root.</li>}>
        {(project) => (
          <ProjectTree project={project} projects={projects()} />
        )}
      </For>
    </ul>
  )
}

function getChildren(projects: ProjectSummary[], parentId: string) {
  return projects.filter(project => project.parentId === parentId)
}

function ProjectTree(props: {
  project: ProjectSummary
  projects: ProjectSummary[]
}) {
  const children = createMemo(() =>
    getChildren(props.projects, props.project.id)
  )

  return (
    <li>
      <button
        class="project-button"
        onClick={() => toProject(props.project.id)}
      >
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