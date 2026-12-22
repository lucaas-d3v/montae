import { useId, type ReactNode } from 'react'
import { Link } from 'react-router-dom'
import styles from './LinkList.module.css'

interface LinkListProps {
  title: string
  items: ReadonlyArray<{ path: string; label: string }>
  /** Guias são páginas estáticas, fora do React Router. */
  outsideApp?: boolean
  children?: ReactNode
}

/** Título e links lado a lado, para seguir navegando. Sem links, não aparece. */
export function LinkList({ title, items, outsideApp = false, children }: LinkListProps) {
  const id = useId()
  if (items.length === 0) return null
  return (
    <nav aria-labelledby={id}>
      <h2 id={id} className={styles.title}>
        {title}
      </h2>
      {children}
      <ul className={styles.list}>
        {items.map(({ path, label }) => (
          <li key={path}>{outsideApp ? <a href={path}>{label}</a> : <Link to={path}>{label}</Link>}</li>
        ))}
      </ul>
    </nav>
  )
}
