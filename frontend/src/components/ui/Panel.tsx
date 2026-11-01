import type { HTMLAttributes, ReactNode } from 'react'
import styles from './Panel.module.css'

interface PanelProps extends Omit<HTMLAttributes<HTMLElement>, 'title'> {
  title?: ReactNode
  eyebrow?: string
  actions?: ReactNode
  tone?: 'default' | 'elevated' | 'subtle'
  as?: 'section' | 'article' | 'div' | 'aside'
  padding?: 'md' | 'sm' | 'none'
  children: ReactNode
}

/** Superfície única; não aninhar painéis em painéis. */
export function Panel({ title, eyebrow, actions, tone = 'default', as = 'section', padding = 'md', className, children, ...rest }: PanelProps) {
  const Tag = as
  return (
    <Tag className={[styles.panel, styles[tone], styles[`pad-${padding}`], className].filter(Boolean).join(' ')} {...rest}>
      {title || actions ? (
        <header className={styles.header}>
          <div>
            {eyebrow ? <p className={styles.eyebrow}>{eyebrow}</p> : null}
            {title ? <h2 className={styles.title}>{title}</h2> : null}
          </div>
          {actions ? <div className={styles.actions}>{actions}</div> : null}
        </header>
      ) : null}
      {children}
    </Tag>
  )
}
