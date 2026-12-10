import { createStore } from 'solid-js'
type Page =
  | { name: 'allProjects' }
  | { name: 'project'; id: string }

const [state, setState] = createStore<{ page: Page }>({
  page: { name: 'allProjects' },
})


export function getPage() {
  return state.page
}

export function toAllProjects() {
  setState(s => { s.page = { name: "allProjects" } })
}

export function toProject(id: string) {
  setState(s => { s.page = { name: 'project', id } })
}


