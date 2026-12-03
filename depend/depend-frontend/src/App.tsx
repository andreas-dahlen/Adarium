import { Errored, For, Loading, createMemo } from 'solid-js'
import { getProjects } from '@api/getProjects.ts'
import './App.css'

export default function App() {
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

  return (
    <ul>
      <For each={projects()} fallback={<li>No depend.json found under --root.</li>}>
        {(project) => <li>{project.id}</li>}
      </For>
    </ul>
  )
}
