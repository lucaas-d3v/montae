import type { ReactNode } from 'react'
import type { Tone } from '../../lib/labels'
import styles from './Badge.module.css'

export function Badge({ tone = 'neutral', children, className }: { tone?: Tone; children: ReactNode; className?: string }) {
  return <span className={[styles.badge, styles[tone], className].filter(Boolean).join(' ')}>{children}</span>
}
