import './index.css'
import AllProjects from './AllProjects.tsx'
import { Show } from 'solid-js'
import Project from './Project.tsx'
import { getPage } from './pageNavigation.ts'

export default function App() {
  return (
    <main>
      <Show when={getPage().name === 'allProjects'} >
        <AllProjects />
      </Show>

      <Show when={getPage().name === 'project'}>
        <Project />
      </Show>
    </main >
  )
}