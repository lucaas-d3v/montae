import { useId, useState, type ReactNode } from 'react'
import { Icon } from './Icon'
import styles from './Disclosure.module.css'

interface DisclosureProps {
  summary: ReactNode
  children: ReactNode
  defaultOpen?: boolean
  open?: boolean
  onToggle?: (open: boolean) => void
  className?: string
}

/** Expansão acessível (botão + região), sem modal. */
export function Disclosure({ summary, children, defaultOpen = false, open, onToggle, className }: DisclosureProps) {
  const [internal, setInternal] = useState(defaultOpen)
  const isOpen = open ?? internal
  const id = useId()
  const toggle = () => {
    const next = !isOpen
    if (open === undefined) setInternal(next)
    onToggle?.(next)
  }
  return (
    <div className={[styles.root, className].filter(Boolean).join(' ')}>
      <button type="button" className={styles.summary} aria-expanded={isOpen} aria-controls={id} onClick={toggle}>
        <Icon name="chevron-right" size={16} className={`${styles.chevron} ${isOpen ? styles.open : ''}`} />
        <span>{summary}</span>
      </button>
      <div id={id} className={styles.content} hidden={!isOpen}>
        {isOpen ? children : null}
      </div>
    </div>
  )
}
