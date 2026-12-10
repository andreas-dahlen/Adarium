# From React to Solid 2.0

This is a short orientation for someone who knows React and is starting on `depend-frontend`, which uses **Solid 2.0** (`solid-js` 2.x, `@solidjs/web`). It explains how Solid thinks, then translates the React habits one by one.

Two warnings before anything else:

- **Most Solid material online is for Solid 1.x**, and 2.0 changed a lot: `createResource`, `Suspense`, `onMount`, the one-argument `createEffect` and `solid-js/store` are gone. If a tutorial imports from `solid-js/web` or `solid-js/store`, it's 1.x.
- The authoritative reference is the installed cheatsheet, [`node_modules/solid-js/CHEATSHEET.md`](node_modules/solid-js/CHEATSHEET.md). When this guide and the cheatsheet disagree, the cheatsheet wins.

## The one big difference: components run once

In React, a component is a function that runs again on every render, and React diffs its output against the previous one. In Solid, **a component function runs exactly once**. It sets up DOM nodes and wires reactive values to them, and then it's done. Later updates don't call the component again; they change the specific text node or attribute that depends on the value that changed.

```tsx
// React: Counter() runs again on every click.
function Counter() {
  const [count, setCount] = useState(0)
  console.log('render') // logs on every click
  return <button onClick={() => setCount(count + 1)}>{count}</button>
}

// Solid: Counter() runs once.
function Counter() {
  const [count, setCount] = createSignal(0)
  console.log('setup') // logs once, ever
  return <button onClick={() => setCount(count() + 1)}>{count()}</button>
}
```

How does the button text update if the component never runs again? Two pieces work together:

1. **A signal is a getter and a setter.** `count` is a function. Calling `count()` returns the value *and* records "whoever is running right now depends on me".
2. **The compiler wraps each dynamic JSX expression in its own tiny effect.** `{count()}` becomes, roughly, "create a text node; whenever this expression's dependencies change, re-run it and update that one node".

So clicking calls `setCount`, the signal notifies the one effect that read it, and that effect updates one text node. No component re-runs and nothing is diffed. This is what people mean by *fine-grained reactivity*. If you know Vue, it's close to Vue's `ref`/`computed` model, without the `.value` and without a virtual DOM.

Almost every Solid rule follows from this model:

| Rule | Why |
|---|---|
| Call signals: `count()`, not `count` | Calling is what reads the value *and* subscribes. `{count}` passes the function itself. |
| Don't read reactive values at the top of a component body | The body runs once, so `const n = count()` there captures the initial value forever. Read inside JSX, a `createMemo`, or an effect's first function. Solid's dev build warns `STRICT_READ_UNTRACKED`. |
| Don't destructure props: use `props.name` | `props` is a reactive object; each `props.name` access is a tracked read. `function C({ name })` reads once at setup, and `name` never updates. |
| Pass values, not signals, to components: `<C value={count()} />` | The compiler makes `props.value` re-read `count()` when the child accesses it. `value={count}` hands the child a function. |
| No `useCallback`, `useMemo` for stability, `React.memo` or dependency arrays | Nothing re-runs, so nothing needs memoising for stability, and dependencies are tracked automatically from what you read. |

## Hooks → primitives

| React | Solid 2.0 | Notes |
|---|---|---|
| `useState(0)` | `createSignal(0)` | Read with `count()`. The setter takes a value or `c => c + 1`. |
| `useState({...})` for nested data, `useReducer` | `createStore({...})` | Read like a plain object: `store.user.name`. Each property is tracked separately. Write through a draft: `setStore(s => { s.user.name = 'B' })`. |
| `useMemo(() => a * 2, [a])` | `createMemo(() => a() * 2)` | No dependency array. For something cheap, a plain function `const double = () => a() * 2` works too: it's tracked wherever it's called. |
| `useEffect(() => {...}, [a])` | `createEffect(() => a(), (value) => {...})` | Two functions: the first *tracks* (read your dependencies there), the second does the side effect with what the first returned. Return a cleanup function from the second. |
| `useEffect(() => {...; return cleanup}, [])` | `onSettled(() => {...; return cleanup})` | Runs once after the component first settles; the cleanup runs when the component is removed. |
| `useRef()` for a DOM element | `let el!: HTMLDivElement` and `<div ref={el} />` | Or a callback: `ref={(el) => ...}`. A ref runs before the element is in the document; do layout work in `onSettled`. |
| `useRef()` for a mutable value | a plain `let` in the component body | The body runs once, so a local variable already persists. |
| `useContext(Ctx)` | `useContext(Ctx)` | Same name. The provider is the context itself: `<Ctx value={v}>`, not `<Ctx.Provider>`. Without a default, a missing provider throws. |
| `useId()` | `createUniqueId()` | |
| `useCallback`, `React.memo` | nothing | See the table above. |
| `useTransition`, `useDeferredValue` | built in: `isPending`, `action`, `createDeferred` | Only when you need them; see the cheatsheet's *Async* and *Actions* sections. |

## JSX differences

| React | Solid 2.0 |
|---|---|
| `className="a"` | `class="a"` |
| `className={clsx('a', { b: on })}` | `class={['a', { b: on() }]}`: arrays and objects are built in |
| `htmlFor`, `tabIndex` | `for`, `tabindex`: HTML attribute names, lowercase |
| `style={{ fontSize: 12 }}` | `style={{ 'font-size': '12px' }}`: CSS property names and units |
| `onChange` on a text input (fires per keystroke) | `onInput`. Solid's `onChange` is the native change event, which fires when the field is committed (blur, Enter) |
| `{items.map(i => <Li key={i.id} />)}` | `<For each={items()}>{(item) => <Li item={item} />}</For>`. No `key`: `<For>` keeps rows by identity, or by `keyed={(i) => i.id}`. `.map` works but rebuilds every row on any change |
| `{cond && <X />}`, `{cond ? <A /> : <B />}` | Both still work. `<Show when={user()} fallback={<B />}>{(u) => <A user={u()} />}</Show>` also narrows the value for you |
| `switch` in render | `<Switch fallback={...}><Match when={...}>...</Match></Switch>` |
| `<Suspense fallback>` | `<Loading fallback>` |
| error boundary class | `<Errored fallback={(error, reset) => ...}>` |
| `createPortal(x, node)` | `<Portal mount={node}>` from `@solidjs/web` |
| `React.lazy` | `lazy(() => import('./Heavy.tsx'))` under `<Loading>` |
| `props.children` | `props.children`; `children(() => props.children)` if you need to inspect them |

One trap that has no React equivalent: **event handler bindings are not reactive.** `onClick={editing() ? save : edit}` picks a handler once, at setup. Decide inside the handler instead: `onClick={() => (editing() ? save() : edit())}`.

## Fetching data

In React you'd fetch in `useEffect` and keep `loading`/`error` state, or use React Query. In Solid 2.0, a `createMemo` that returns a Promise *is* the async value. Reading it before it resolves suspends the nearest `<Loading>` boundary, and a rejection goes to the nearest `<Errored>`. This app already does exactly this in [`src/App.tsx`](src/App.tsx):

```tsx
function ProjectList() {
  const projects = createMemo(() => getProjects()) // a Promise, so it's async
  return <For each={projects()}>{(project) => <li>{project.id}</li>}</For>
}

// higher up:
<Errored fallback={(error, reset) => <button onClick={reset}>Retry</button>}>
  <Loading fallback={<p>Loading projects…</p>}>
    <ProjectList />
  </Loading>
</Errored>
```

There's no `isLoading` flag to check and no `data | undefined` to narrow: inside the boundary, `projects()` is the array. If the memo reads a signal (`createMemo(() => getConfig(selectedId()))`), changing that signal re-fetches automatically. After you change something on the server, `refresh(projects)` asks again.

## State outside components (and why you don't need Zustand)

Yes: **signals and stores work in any `.ts` file**, not only in components. Reactivity in Solid isn't attached to components at all; a signal is just an object that knows who read it. That's the whole reason Zustand exists in React and not here: React only updates when a component re-renders, so state outside React needs a library to tell components to re-render (Zustand uses `useSyncExternalStore` and selectors for that). In Solid, any JSX expression that reads a signal subscribes to it directly, wherever the signal lives. A store exported from a module *is* a global store, already with per-property updates, which is what Zustand's selectors approximate.

```ts
// src/stores/selection.ts: a plain module, no JSX
import { createSignal, createStore } from 'solid-js'

const [selectedProjectId, setSelectedProjectId] = createSignal<string | null>(null)

const [filters, setFilters] = createStore({ search: '', onlyProblems: false })

// Export the readers, and functions for the writes, so every change goes through one place.
export { selectedProjectId, filters }

export function selectProject(id: string) {
  setSelectedProjectId(id)
}

export function setSearch(text: string) {
  setFilters((f) => {
    f.search = text
  })
}

// Derived state: a plain function is tracked wherever it's called.
export const isFiltering = () => filters.search !== '' || filters.onlyProblems
```

```tsx
// any component
import { selectedProjectId, selectProject, filters } from './stores/selection.ts'

function ProjectRow(props: { id: string; name: string }) {
  return (
    <li
      class={{ selected: selectedProjectId() === props.id }}
      onClick={() => selectProject(props.id)}
    >
      {props.name}
    </li>
  )
}
```

Clicking a row updates every row's `selected` class, with no provider, hook or subscription code. Only the `class` binding that compared against the old and new id actually changes.

A few limits apply:

- **Effects need an owner.** A `createEffect` at module scope has nothing to dispose it, and the dev build warns `NO_OWNER_EFFECT`. Keep effects in components, where the component owns them. Signals, stores and plain derived functions are fine anywhere.
- **Write in event handlers or functions they call, not in a memo, an effect's tracking function or a component body.** The dev build throws on those writes.
- **Module scope is shared by everything that imports it.** In this app that's what you want: it's a client-only single-page app, and there's one user. If state should belong to *part* of the tree (two project panes, each with its own selection), or the app ever renders on the server, create the store in a function and hand it down with context instead:

  ```tsx
  const SelectionContext = createContext<ReturnType<typeof createSelection>>()

  <SelectionContext value={createSelection()}>
    <ProjectPane />
  </SelectionContext>

  // inside ProjectPane or below:
  const selection = useContext(SelectionContext)
  ```

  The Solid cheatsheet recommends this as the portable default (see its *Context* section). Module state is the simpler choice while the app stays client-only.

## Timing surprises

These come up in practice and look like bugs if you don't know them:

- **Reads lag writes.** After `setCount(1)`, `count()` still returns the old value until the current microtask ends. Updates are batched automatically; React's `batch`/`flushSync` equivalent is `flush()`, mostly for tests.
- **Effects always re-run when their tracking function re-runs**, even if it returned the same value. To react only to real changes, read a `createMemo` in the tracking function: a memo stops propagation when its value is `===` the previous one.
- **Text inputs aren't strictly controlled.** `value={draft()}` writes the DOM only when that binding re-runs. Keep what's being typed in a signal updated `onInput`, and commit on `onChange` or submit (the cheatsheet's *Form inputs* has the pattern).

## Where to look next

- [`node_modules/solid-js/CHEATSHEET.md`](node_modules/solid-js/CHEATSHEET.md): every primitive, with its exact form, and the full 1.x → 2.0 change list.
- Dev-mode warnings print a code such as `[STRICT_READ_UNTRACKED]`. Each code is explained, with its fix, in `node_modules/solid-js/skills/reactivity-diagnostics/SKILL.md`.
- <https://docs.solidjs.com>: the official 2.0 documentation.
- [`CLAUDE.md`](CLAUDE.md): how this frontend is organised and how to check a change.
