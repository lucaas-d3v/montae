import type { CatalogResponse, ComponentOut, Currency, PriceFreshness, PriceOut, SoldBy } from '../../api/dto'
import { daysSince, formatDayMonthBR, parseIsoDate } from '../../lib/dates'
import { formatBRL } from '../../lib/money'
import type { Buying } from '../../lib/url'
import type { Tone } from '../../lib/labels'

/**
 * - `registered`: preço dentro da janela recente da API.
 * - `aging`: entre a janela recente e a máxima; recomendável, com aviso para conferir na loja.
 * - `stale`: acima da janela máxima (ou no futuro).
 * - `unavailable`: a oferta foi registrada explicitamente como fora de estoque.
 * - `none`: não há preço.
 */
export type PriceState = 'registered' | 'aging' | 'stale' | 'unavailable' | 'none'

export const PRICE_STATE_LABELS: Record<PriceState, { label: string; tone: Tone }> = {
  registered: { label: 'Preço recente', tone: 'neutral' },
  aging: { label: 'Confira na loja', tone: 'warning' },
  stale: { label: 'Preço desatualizado', tone: 'warning' },
  unavailable: { label: 'Oferta indisponível', tone: 'error' },
  none: { label: 'Sem preço registrado', tone: 'neutral' },
}

export function priceNotice(observedIso: string | null): string | null {
  return observedIso ? `Preço visto em ${formatDayMonthBR(observedIso)}, confira na loja` : null
}

/** Estado derivado diretamente do campo `freshness` devolvido pela API, sem recalcular a janela. */
export function priceStateOf(
  price: { freshness: PriceFreshness | null; inStock: boolean | null } | null,
): PriceState {
  if (!price) return 'none'
  if (price.inStock === false) return 'unavailable'
  if (price.freshness === 'stale') return 'stale'
  if (price.freshness === 'aging') return 'aging'
  return 'registered'
}

export interface ComponentPrice {
  cents: number
  /** Valor no PIX, quando a loja o informa. Nunca entra em soma, filtro ou ordenação. */
  pixCents: number | null
  currency: Currency
  store: string | null
  url: string | null
  observedIso: string | null
  freshness: PriceFreshness | null
  inStock: boolean | null
  note: string | null
}

/** Preço em destaque escolhido pelo backend (`price_*`); `null` quando não há nenhum. */
export function componentPrice(component: ComponentOut): ComponentPrice | null {
  if (component.price_cents === null || component.price_currency === null) return null
  return {
    cents: component.price_cents,
    currency: component.price_currency,
    pixCents: component.pix_price_cents,
    store: component.price_store,
    url: component.price_url,
    observedIso: component.price_updated_at,
    freshness: component.price_freshness,
    inStock: component.price_in_stock,
    note: component.price_note,
  }
}

/** Preço utilizável em somas em BRL. Outras moedas nunca são convertidas. */
export function comparablePriceCents(component: ComponentOut): number | null {
  return component.price_currency === 'BRL' ? component.price_cents : null
}

export function offerPrice(offer: PriceOut): { freshness: PriceFreshness | null; inStock: boolean | null } {
  return { freshness: offer.freshness, inStock: offer.in_stock }
}

/** BRL no padrão brasileiro; outras moedas com o código, sem conversão. */
export function formatMoney(cents: number, currency: Currency): string {
  if (currency === 'BRL') return formatBRL(cents)
  return `${currency} ${formatBRL(cents).replace('R$ ', '')}`
}

/** "R$ 594,99 no PIX", ou nada quando a loja não informou esse valor. */
export function pixText(pixCents: number | null, currency: Currency): string | null {
  return pixCents === null ? null : `${formatMoney(pixCents, currency)} no PIX`
}

export interface CatalogPriceSummary {
  total: number
  withPrice: number
  aging: number
  stale: number
  oldestIso: string | null
  newestIso: string | null
  newestDaysAgo: number | null
}

/** Resumo calculado sempre a partir dos dados da API; nada de datas fixas na interface. */
export function summarizePrices(response: CatalogResponse, now: Date = new Date()): CatalogPriceSummary {
  let withPrice = 0
  let aging = 0
  let stale = 0
  let oldest: { iso: string; time: number } | null = null
  let newest: { iso: string; time: number } | null = null
  for (const component of response.components) {
    const price = componentPrice(component)
    if (!price) continue
    withPrice += 1
    if (price.freshness === 'aging') aging += 1
    if (price.freshness === 'stale') stale += 1
    const date = parseIsoDate(price.observedIso)
    if (date && price.observedIso) {
      if (!oldest || date.getTime() < oldest.time) oldest = { iso: price.observedIso, time: date.getTime() }
      if (!newest || date.getTime() > newest.time) newest = { iso: price.observedIso, time: date.getTime() }
    }
  }
  return {
    total: response.components.length,
    withPrice,
    aging,
    stale,
    oldestIso: oldest?.iso ?? null,
    newestIso: newest?.iso ?? null,
    newestDaysAgo: daysSince(newest?.iso ?? null, now),
  }
}

/** Quem vende a oferta, para a pessoa saber com quem está comprando. */
export function sellerText(soldBy: SoldBy | null, store: string, seller: string | null = null): string {
  if (soldBy === 'store') return `Vendido pela própria ${store}`
  if (soldBy === 'official') return `Vendido pela loja oficial ${seller ? `${seller} ` : ''}dentro da ${store}`
  return soldBy === 'partner' ? `Vendido por ${seller ?? 'um parceiro'} dentro da ${store}` : 'Não deu para saber quem vende'
}

/** "Importado: inclui cerca de R$ 13,20 de imposto", ou nada em oferta nacional. */
export function importText(taxCents: number | null, currency: Currency): string | null {
  return taxCents === null ? null : `Importado: inclui cerca de ${formatMoney(taxCents, currency)} de imposto`
}

const NO_OFFER = {
  price_id: null,
  price_cents: null,
  pix_price_cents: null,
  import_tax_cents: null,
  price_currency: null,
  price_store: null,
  price_source: null,
  price_url: null,
  price_updated_at: null,
  price_freshness: null,
  price_in_stock: null,
  price_note: null,
  price_origin: null,
} satisfies Partial<ComponentOut>

/** A peça com esta oferta em destaque, pelo preço no PIX quando a pessoa paga assim e a loja o informa. */
export function withOffer(component: ComponentOut, offer: PriceOut, pix: boolean): ComponentOut {
  return {
    ...component,
    price_id: offer.id,
    price_cents: (pix ? offer.pix_price_cents : null) ?? offer.price_cents,
    pix_price_cents: offer.pix_price_cents,
    import_tax_cents: offer.import_tax_cents,
    price_currency: offer.currency,
    price_store: offer.store,
    price_source: offer.source,
    price_url: offer.url,
    price_updated_at: offer.last_updated_iso8601,
    price_freshness: offer.freshness,
    price_in_stock: offer.in_stock,
    price_note: offer.note,
    price_origin: offer.origin,
  }
}

/**
 * O catálogo como a pessoa vai comprar: em destaque fica a oferta que o motor escolhe para isso, pelo preço no
 * PIX quando ela paga assim e a loja o informa. No modo seguro, peça sem oferta da própria loja
 * nem de loja oficial fica sem preço.
 */
export function catalogFor(byId: ReadonlyMap<string, ComponentOut>, buying: Buying): ReadonlyMap<string, ComponentOut> {
  if (!buying.pix && !buying.safe) return byId
  return new Map(
    [...byId].map(([id, component]) => {
      const offerId = buying.safe ? (buying.pix ? component.store_pix_price_id : component.store_price_id) : component.pix_price_id
      const offer = component.prices.find((price) => price.id === offerId)
      if (!offer) return [id, buying.safe ? { ...component, ...NO_OFFER } : component]
      return [id, withOffer(component, offer, buying.pix)]
    }),
  )
}
