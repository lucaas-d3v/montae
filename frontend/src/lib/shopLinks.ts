import type { PriceOut } from '../api/dto.ts'
import { offerHref } from '../api/client'
import { formatBRL } from './money'
import { searchStores, type Screen } from './storeSearch'

export interface ShopLink {
  store: string
  href: string
  label: string
}

/** O anúncio conferido na loja que paga comissão: em estoque, dentro da validade, o mais barato. */
export function paidOffer(prices: readonly PriceOut[], store: string): PriceOut | null {
  return prices
    .filter((offer) => offer.store === store && offer.currency === 'BRL' && offer.url !== null && offer.in_stock === true && offer.freshness !== 'stale')
    .reduce<PriceOut | null>((best, offer) => (best === null || offer.price_cents < best.price_cents ? offer : best), null)
}

/**
 * Os botões de loja de uma peça. Onde há anúncio conferido, o botão vai direto nele; onde não há, abre a busca.
 * Se o anúncio custa diferente do preço da lista, o botão diz quanto: ninguém descobre o valor maior só na loja.
 */
export function shopLinks(query: string, prices: readonly PriceOut[], listedCents: number | null, screen?: Screen): ShopLink[] {
  return searchStores().map((store) => {
    const offer = paidOffer(prices, store.name)
    if (offer === null) return { store: store.name, href: store.href(query, screen), label: `Buscar na ${store.name}` }
    const label = offer.price_cents === listedCents ? `Comprar na ${store.name}` : `${store.name}: ${formatBRL(offer.price_cents)}`
    return { store: store.name, href: offerHref(offer.id), label }
  })
}
