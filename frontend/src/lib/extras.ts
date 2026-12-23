import { SMALL_STORAGE_GB } from './notices.ts'

/** De quem é uma compra: `null` quando a página não deixa claro quem vende. */
export interface Purchase {
  store: string
  sold_by: 'store' | 'partner' | null
  seller: string | null
}

const LIST = new Intl.ListFormat('pt-BR', { type: 'conjunction' })

/** Em quantos vendedores a compra se divide. O valor do frete depende do CEP e não é estimado. */
export function shippingText(purchases: readonly Purchase[] | null): string {
  if (purchases === null || purchases.length === 0) return 'cada loja cobra o seu.'
  const stores = new Set<string>()
  const partners = new Map<string, Set<string>>()
  let unknown = false
  for (const { store, sold_by, seller } of purchases) {
    if (sold_by === 'store') stores.add(store)
    else if (sold_by === 'partner' && seller) partners.set(store, (partners.get(store) ?? new Set()).add(seller))
    else unknown = true
  }
  const inside = [...partners].map(([store, sellers]) => `dentro da ${store}, ${LIST.format(sellers)}`)
  const total = stores.size + [...partners.values()].reduce((sum, sellers) => sum + sellers.size, 0)
  if (total === 0) return 'cada vendedor cobra o seu.'
  if (total === 1 && !unknown) return purchases.length === 1 ? 'o vendedor cobra à parte.' : 'tudo sai do mesmo vendedor, que cobra à parte.'
  const names = [LIST.format(stores), ...inside].filter(Boolean).join('; ')
  return `a compra se divide em ${unknown ? 'pelo menos ' : ''}${total} ${total === 1 ? 'vendedor' : 'vendedores'} (${names}). O frete costuma vir separado: some o de todos antes de pagar.`
}

export interface Extra {
  label: string
  text: string
}

/** Abaixo disso cabem poucos jogos grandes. O SSD menor que `SMALL_STORAGE_GB` tem aviso próprio, antes do total. */
const ROOMY_STORAGE_GB = 480

/** O que um PC precisa e a soma das peças não cobre, para o total não enganar quem monta o primeiro. */
export function notIncluded({ storageGb = null, boardOwned = false, purchases = null }: { storageGb?: number | null; boardOwned?: boolean; purchases?: readonly Purchase[] | null } = {}): Extra[] {
  return [
    { label: 'Frete', text: shippingText(purchases) },
    { label: 'Tela e acessórios', text: 'monitor, teclado, mouse e fone ou caixa de som.' },
    { label: 'Internet sem cabo', text: `não conferimos se ${boardOwned ? 'a sua' : 'esta'} placa-mãe tem Wi-Fi. Se não tiver, um adaptador USB resolve.` },
    { label: 'Sistema', text: 'a licença do Windows é paga à parte. O Linux é gratuito.' },
    ...(storageGb !== null && storageGb >= SMALL_STORAGE_GB && storageGb < ROOMY_STORAGE_GB ? [{ label: 'Espaço no SSD', text: `com ${storageGb} GB cabem o sistema e um ou dois jogos grandes. Um segundo SSD pode ficar para depois.` }] : []),
  ]
}
