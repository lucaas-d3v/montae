import { useId, useRef, type KeyboardEvent } from 'react'
import { tabIds } from './tabIds'
import styles from './Tabs.module.css'

export interface TabItem<T extends string> {
  id: T
  label: string
  count?: number
}

interface TabsProps<T extends string> {
  label: string
  items: ReadonlyArray<TabItem<T>>
  value: T
  onChange: (id: T) => void
  /** Prefixo dos ids; o painel correspondente deve usar `tabIds(prefixo, valor).panel`. */
  idPrefix?: string
}

/** Tabs WAI-ARIA com seleção automática e teclas de seta/Home/End. */
export function Tabs<T extends string>({ label, items, value, onChange, idPrefix }: TabsProps<T>) {
  const generated = useId()
  const prefix = idPrefix ?? generated
  const listRef = useRef<HTMLDivElement>(null)

  const onKeyDown = (event: KeyboardEvent<HTMLDivElement>) => {
    const index = items.findIndex((item) => item.id === value)
    if (index < 0) return
    let next = index
    if (event.key === 'ArrowRight') next = (index + 1) % items.length
    else if (event.key === 'ArrowLeft') next = (index - 1 + items.length) % items.length
    else if (event.key === 'Home') next = 0
    else if (event.key === 'End') next = items.length - 1
    else return
    event.preventDefault()
    const target = items[next]
    if (!target) return
    onChange(target.id)
    const button = listRef.current?.querySelector<HTMLButtonElement>(`#${CSS.escape(tabIds(prefix, target.id).tab)}`)
    button?.focus()
  }

  return (
    <div ref={listRef} role="tablist" aria-label={label} className={styles.list} onKeyDown={onKeyDown}>
      {items.map((item) => {
        const ids = tabIds(prefix, item.id)
        const selected = item.id === value
        return (
          <button
            key={item.id}
            type="button"
            role="tab"
            id={ids.tab}
            aria-selected={selected}
            aria-controls={ids.panel}
            tabIndex={selected ? 0 : -1}
            className={`${styles.tab} ${selected ? styles.selected : ''}`}
            onClick={() => onChange(item.id)}
          >
            <span>{item.label}</span>
            {item.count !== undefined ? <span className={`${styles.count} num`}>{item.count}</span> : null}
          </button>
        )
      })}
    </div>
  )
}
