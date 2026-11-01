import type { ReactNode } from 'react'
import styles from './DefinitionList.module.css'

export interface DefinitionItem {
  term: string
  value: ReactNode
  mono?: boolean
}

export function DefinitionList({ items, columns = 2, className }: { items: DefinitionItem[]; columns?: 1 | 2 | 3; className?: string }) {
  if (items.length === 0) return null
  return (
    <dl className={[styles.list, styles[`cols-${columns}`], className].filter(Boolean).join(' ')}>
      {items.map((item) => (
        <div key={item.term} className={styles.item}>
          <dt className={styles.term}>{item.term}</dt>
          <dd className={`${styles.value} ${item.mono ? 'mono' : ''}`}>{item.value}</dd>
        </div>
      ))}
    </dl>
  )
}
