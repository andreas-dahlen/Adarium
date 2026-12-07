import { Show } from 'solid-js'
import { getPage, toAllProjects } from './pageNavigation.ts'

export default function Project() {
  const page = () => {
    const current = getPage()
    return current.name === 'project' ? current : undefined
  }

  return (
    <>
      <button onClick={() => toAllProjects()}>back</button>
      <Show when={page()}>
        {(project) => (
          <div>{project().id}</div>
        )}
      </Show>
    </>
  )
}