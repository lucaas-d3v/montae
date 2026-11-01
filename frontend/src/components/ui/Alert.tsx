import type { ReactNode } from 'react'
import type { Tone } from '../../lib/labels'
import { Icon, type IconName } from './Icon'
import styles from './Alert.module.css'

interface AlertProps {
  tone?: Tone
  title?: string
  children?: ReactNode
  actions?: ReactNode
  /** `alert` interrompe leitores de tela; use só para erros que bloqueiam a tarefa. */
  live?: 'alert' | 'status' | 'none'
  className?: string
}

const ICONS: Record<Tone, IconName> = {
  neutral: 'info',
  primary: 'info',
  success: 'check',
  warning: 'alert',
  error: 'alert',
  info: 'info',
}

export function Alert({ tone = 'info', title, children, actions, live = 'status', className }: AlertProps) {
  return (
    <div className={[styles.alert, styles[tone], className].filter(Boolean).join(' ')} role={live === 'none' ? undefined : live}>
      <Icon name={ICONS[tone]} size={18} className={styles.icon} />
      <div className={styles.body}>
        {title ? <p className={styles.title}>{title}</p> : null}
        {children ? <div className={styles.content}>{children}</div> : null}
        {actions ? <div className={styles.actions}>{actions}</div> : null}
      </div>
    </div>
  )
}
