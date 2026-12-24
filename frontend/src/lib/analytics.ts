import { goatcounterUrl, hitUrl, type Hit } from './goatcounter'
import { isSearchLink } from './storeSearch'

const BASE = goatcounterUrl(import.meta.env.VITE_GOATCOUNTER)

export const COUNTS_VISITS = BASE !== null

function optedOut(): boolean {
  return navigator.doNotTrack === '1' || (navigator as { globalPrivacyControl?: boolean }).globalPrivacyControl === true
}

/** Uma imagem de 1 px: sem script de terceiros, cookie nem armazenamento, e sem mandar o endereço da página. */
function send(hit: Hit): void {
  if (BASE === null || optedOut()) return
  const image = new Image()
  image.referrerPolicy = 'no-referrer'
  image.src = hitUrl(BASE, hit)
}

let firstView = true

export function countView(path: string, search: string): void {
  // O site de origem e a campanha só valem para a chegada: depois, a pessoa já está no Montaê.
  send(firstView ? { path, search, referrer: document.referrer, origin: window.location.origin } : { path })
  firstView = false
}

export type CountedEvent = 'montagem' | 'montagem-sem-resultado' | 'ir-para-loja' | 'procurar-na-loja'

export function countEvent(path: CountedEvent): void {
  send({ path, event: true })
}

/** Conta a saída para a loja em qualquer tela, sem espalhar a chamada por cada botão. */
export function countStoreClicks(event: MouseEvent): void {
  const link = event.target instanceof Element ? event.target.closest('a[href]') : null
  if (!(link instanceof HTMLAnchorElement)) return
  const url = new URL(link.href)
  if (url.pathname.startsWith('/r/')) countEvent('ir-para-loja')
  else if (isSearchLink(url)) countEvent('procurar-na-loja')
}
