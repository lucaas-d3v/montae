import type { ComponentOut } from '../../api/dto'
import { Badge } from '../../components/ui/Badge'
import { Icon } from '../../components/ui/Icon'
import { unconfirmedNoteId } from './buildStatus'
import styles from './UnconfirmedNote.module.css'

/** Aviso de peça à venda sem montagem confirmada. Vem antes do botão da bancada, que aponta para ele. */
export function UnconfirmedNote({ component, className }: { component: ComponentOut; className?: string | undefined }) {
  const id = unconfirmedNoteId(component)
  if (!id) return null
  return (
    <p id={id} className={[styles.note, className].filter(Boolean).join(' ')}>
      <Badge tone="warning">
        <Icon name="alert" size={12} /> Sem PC confirmado
      </Badge>
      <span>Ainda não confirmamos nenhum PC que funcione com esta peça. Confira antes de comprar.</span>
    </p>
  )
}
