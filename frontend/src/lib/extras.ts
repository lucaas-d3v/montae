import { SMALL_STORAGE_GB } from './notices.ts'

export interface Extra {
  label: string
  text: string
}

/** Abaixo disso cabem poucos jogos grandes. O SSD menor que `SMALL_STORAGE_GB` tem aviso próprio, antes do total. */
const ROOMY_STORAGE_GB = 480

/** O que um PC precisa e a soma das peças não cobre, para o total não enganar quem monta o primeiro. */
export function notIncluded({ storageGb = null, boardOwned = false }: { storageGb?: number | null; boardOwned?: boolean } = {}): Extra[] {
  return [
    { label: 'Frete', text: 'cada loja cobra o seu.' },
    { label: 'Tela e acessórios', text: 'monitor, teclado, mouse e fone ou caixa de som.' },
    { label: 'Internet sem cabo', text: `não conferimos se ${boardOwned ? 'a sua' : 'esta'} placa-mãe tem Wi-Fi. Se não tiver, um adaptador USB resolve.` },
    { label: 'Sistema', text: 'a licença do Windows é paga à parte. O Linux é gratuito.' },
    ...(storageGb !== null && storageGb >= SMALL_STORAGE_GB && storageGb < ROOMY_STORAGE_GB ? [{ label: 'Espaço no SSD', text: `com ${storageGb} GB cabem o sistema e um ou dois jogos grandes. Um segundo SSD pode ficar para depois.` }] : []),
  ]
}
