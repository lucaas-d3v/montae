export interface Extra {
  label: string
  text: string
}

/** Abaixo disso, o Windows 11 (mínimo de 64 GB, segundo a Microsoft) deixa pouco espaço para jogos. */
const ROOMY_STORAGE_GB = 240

/** O que um PC precisa e a soma das peças não cobre, para o total não enganar quem monta o primeiro. */
export function notIncluded({ storageGb = null, boardOwned = false }: { storageGb?: number | null; boardOwned?: boolean } = {}): Extra[] {
  return [
    { label: 'Frete', text: 'cada loja cobra o seu.' },
    { label: 'Tela e acessórios', text: 'monitor, teclado, mouse e fone ou caixa de som.' },
    { label: 'Internet sem cabo', text: `não conferimos se ${boardOwned ? 'a sua' : 'esta'} placa-mãe tem Wi-Fi. Se não tiver, um adaptador USB resolve.` },
    { label: 'Sistema', text: 'a licença do Windows é paga à parte. O Linux é gratuito.' },
    ...(storageGb !== null && storageGb < ROOMY_STORAGE_GB ? [{ label: 'Espaço para jogos', text: `com ${storageGb} GB cabem o sistema e alguns programas. Um segundo SSD pode ficar para depois.` }] : []),
  ]
}
