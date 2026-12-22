import type { ComponentOut } from '../../api/dto'

/** Id do aviso de peça sem montagem confirmada, para o botão que a leva à bancada citar; nada sem aviso. */
export function unconfirmedNoteId(component: ComponentOut): string | undefined {
  return component.build_status === 'unconfirmed' ? `sem-confirmacao-${component.id}` : undefined
}
