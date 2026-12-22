import type { CatalogResponse, ComponentOut, Currency, PriceFreshness, PriceOut } from '../../api/dto'
import { daysSince, formatDayMonthBR, parseIsoDate } from '../../lib/dates'
import { formatBRL } from '../../lib/money'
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

/** "Importado: inclui cerca de R$ 13,20 de imposto", ou nada em oferta nacional. */
export function importText(taxCents: number | null, currency: Currency): string | null {
  return taxCents === null ? null : `Importado: inclui cerca de ${formatMoney(taxCents, currency)} de imposto`
}

/**
 * O catálogo como quem paga no PIX o vê: em destaque fica a oferta que o motor escolhe para isso
 * (`pix_price_id`), pelo preço no PIX quando a loja o informa.
 */
export function catalogWithPix(byId: ReadonlyMap<string, ComponentOut>): ReadonlyMap<string, ComponentOut> {
  return new Map(
    [...byId].map(([id, component]) => {
      const offer = component.prices.find((price) => price.id === component.pix_price_id)
      if (!offer) return [id, component]
      const priced: ComponentOut = {
        ...component,
        price_id: offer.id,
        price_cents: offer.pix_price_cents ?? offer.price_cents,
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
      return [id, priced]
    }),
  )
}
