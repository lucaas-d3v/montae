import type { AnchorHTMLAttributes, ReactNode } from 'react'
import { Icon } from './Icon'
import styles from './ExternalLink.module.css'

interface ExternalLinkProps extends AnchorHTMLAttributes<HTMLAnchorElement> {
  href: string
  children: ReactNode
  /** Links comerciais levam `sponsored`; links de referência técnica, não. */
  sponsored?: boolean
  variant?: 'inline' | 'button'
}

/** Saída do Montaê: nova aba, sem referrer, texto oculto informando a abertura. */
export function ExternalLink({ href, children, sponsored = false, variant = 'inline', className, ...rest }: ExternalLinkProps) {
  const rel = sponsored ? 'noopener noreferrer sponsored' : 'noopener noreferrer'
  return (
    <a href={href} target="_blank" rel={rel} className={[styles.link, styles[variant], className].filter(Boolean).join(' ')} {...rest}>
      <span>{children}</span>
      <Icon name="external" size={14} />
      <span className="sr-only"> (abre em nova aba)</span>
    </a>
  )
}
