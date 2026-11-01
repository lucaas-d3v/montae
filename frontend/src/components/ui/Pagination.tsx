import type { PageInfoOut } from '../../api/dto'
import { Button } from './Button'
import styles from './Pagination.module.css'

interface PaginationProps {
  info: PageInfoOut
  onPage: (page: number) => void
  label: string
  disabled?: boolean
}

export function Pagination({ info, onPage, label, disabled }: PaginationProps) {
  if (info.total_pages <= 1) return null
  const page = info.page
  return (
    <nav className={styles.nav} aria-label={label}>
      <Button size="sm" disabled={disabled || page <= 1} onClick={() => onPage(page - 1)}>
        Anterior
      </Button>
      <span className={`${styles.status} num`} aria-live="polite">
        Página {page} de {info.total_pages}
      </span>
      <Button size="sm" disabled={disabled || !info.has_next} onClick={() => onPage(info.next_page ?? page + 1)}>
        Próxima
      </Button>
    </nav>
  )
}
