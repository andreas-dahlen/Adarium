import './index.css'
import AllProjects from './pages/AllProjects.tsx'
import { Show } from 'solid-js'
import Project from './pages/Project.tsx'
import { getPage } from './stores/pageNavigation.ts'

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