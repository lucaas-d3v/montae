import type { StatusLabel } from '../../lib/labels'
import { Icon } from './Icon'
import styles from './StatusPill.module.css'

interface StatusPillProps {
  status: StatusLabel
  /** `short` cabe em linhas densas; `label` é o texto completo. */
  variant?: 'short' | 'full'
  prefix?: string
}

/** Estado com texto e ícone; a cor nunca é o único portador de significado. */
export function StatusPill({ status, variant = 'full', prefix }: StatusPillProps) {
  const text = variant === 'short' ? status.short : status.label
  return (
    <span className={`${styles.pill} ${styles[status.tone]}`} title={status.description || undefined}>
      <Icon name={status.icon} size={14} />
      <span>
        {prefix ? <span className={styles.prefix}>{prefix}: </span> : null}
        {text}
      </span>
    </span>
  )
}
