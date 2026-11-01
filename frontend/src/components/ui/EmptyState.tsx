import type { ReactNode } from 'react'
import { Icon, type IconName } from './Icon'
import styles from './EmptyState.module.css'

interface EmptyStateProps {
  icon?: IconName
  title: string
  description?: ReactNode
  actions?: ReactNode
  tone?: 'neutral' | 'error'
}

export function EmptyState({ icon = 'info', title, description, actions, tone = 'neutral' }: EmptyStateProps) {
  return (
    <div className={`${styles.empty} ${tone === 'error' ? styles.error : ''}`}>
      <div className={styles.icon}>
        <Icon name={icon} size={24} />
      </div>
      <h2 className={styles.title}>{title}</h2>
      {description ? <div className={styles.description}>{description}</div> : null}
      {actions ? <div className={styles.actions}>{actions}</div> : null}
    </div>
  )
}
