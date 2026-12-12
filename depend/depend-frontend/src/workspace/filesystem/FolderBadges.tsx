import { Show } from 'solid-js'
import type { FolderIndicators } from './collapsedFolderIndicators.ts'
import css from './FolderBadges.module.css'

/** A collapsed folder's two counts, side by side and never added together.
A zero count isn't shown. Provisional, until the interaction design. */
export function FolderBadges(props: { indicators: FolderIndicators }) {
  const violations = () => props.indicators.violations
  const unclassified = () => props.indicators.unclassifiedFiles
  const plural = (count: number, one: string, many: string) => `${count} ${count === 1 ? one : many}`

  return (
    <span class={css.badges}>
      <Show when={violations() > 0}>
        <span
          class={css.badge}
          data-kind="violations"
          data-status={props.indicators.worstStatus}
          title={`${plural(violations(), 'violation', 'violations')} in imports from files inside`}
        >
          <span aria-hidden="true">⚠ {violations()}</span>
          <span class={css.visuallyHidden}>
            {plural(violations(), 'violation', 'violations')} inside
          </span>
        </span>
      </Show>
      <Show when={unclassified() > 0}>
        <span
          class={css.badge}
          data-kind="unclassified"
          title={`${plural(unclassified(), 'file', 'files')} inside with no namespace`}
        >
          <span aria-hidden="true">? {unclassified()}</span>
          <span class={css.visuallyHidden}>
            {plural(unclassified(), 'file', 'files')} with no namespace inside
          </span>
        </span>
      </Show>
    </span>
  )
}
