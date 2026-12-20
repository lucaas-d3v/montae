import type { CatalogResponse, ComponentOut, Currency, PriceFreshness, PriceOut } from '../../api/dto'
import { daysSince, formatDateBR, parseIsoDate } from '../../lib/dates'
import { formatBRL } from '../../lib/money'
import type { Tone } from '../../lib/labels'

/**
 * Estado exibido para um preço. O frescor vem pronto da API (`freshness`), avaliado pelo backend contra
 * o instante da resposta; a interface não recalcula janelas.
 * - `fresh`: até `catalog.fresh_price_days`.
 * - `aging`: entre as duas janelas; ainda recomendável, com aviso para conferir na loja.
 * - `stale`: acima de `catalog.max_price_age_days`; não entra em recomendações.
 * - `registered`: a API não conseguiu avaliar a data; nunca é tratado como recente.
 * - `unavailable`: a oferta foi registrada explicitamente como fora de estoque.
 * - `none`: não há preço.
 */
export type PriceState = 'fresh' | 'aging' | 'stale' | 'registered' | 'unavailable' | 'none'

export const PRICE_STATE_LABELS: Record<PriceState, { label: string; tone: Tone }> = {
  fresh: { label: 'Preço recente', tone: 'neutral' },
  aging: { label: 'Confira na loja', tone: 'warning' },
  stale: { label: 'Preço desatualizado', tone: 'warning' },
  registered: { label: 'Preço registrado', tone: 'neutral' },
  unavailable: { label: 'Oferta indisponível', tone: 'error' },
  none: { label: 'Sem preço registrado', tone: 'neutral' },
}

export function priceStateOf(price: { freshness: PriceFreshness | null; inStock: boolean | null } | null): PriceState {
  if (!price) return 'none'
  if (price.inStock === false) return 'unavailable'
  return price.freshness ?? 'registered'
}

/** "Preço visto em 25/10/2026 — confira na loja", o aviso de preço `aging`. */
export function agingNotice(observedIso: string | null): string {
  return observedIso ? `Preço visto em ${formatDateBR(observedIso)} — confira na loja` : 'Confira o preço na loja'
}

/** Rótulo do estado; para `aging`, o aviso completo com a data observada. */
export function priceStateText(state: PriceState, observedIso: string | null): string {
  return state === 'aging' ? agingNotice(observedIso) : PRICE_STATE_LABELS[state].label
}

export interface ComponentPrice {
  cents: number
  currency: Currency
  store: string | null
  url: string | null
  observedIso: string | null
  inStock: boolean | null
  note: string | null
  freshness: PriceFreshness | null
}

/** Preço em destaque escolhido pelo backend (`price_*`); `null` quando não há nenhum. */
export function componentPrice(component: ComponentOut): ComponentPrice | null {
  if (component.price_cents === null || component.price_currency === null) return null
  return {
    cents: component.price_cents,
    currency: component.price_currency,
    store: component.price_store,
    url: component.price_url,
    observedIso: component.price_updated_at,
    inStock: component.price_in_stock,
    note: component.price_note,
    freshness: component.price_freshness,
  }
}

/** Preço utilizável em somas em BRL. Outras moedas nunca são convertidas. */
export function comparablePriceCents(component: ComponentOut): number | null {
  return component.price_currency === 'BRL' ? component.price_cents : null
}

export function offerPrice(offer: PriceOut): { observedIso: string; inStock: boolean | null; freshness: PriceFreshness | null } {
  return { observedIso: offer.last_updated_iso8601, inStock: offer.in_stock, freshness: offer.freshness }
}

/** BRL no padrão brasileiro; outras moedas com o código, sem conversão. */
export function formatMoney(cents: number, currency: Currency): string {
  if (currency === 'BRL') return formatBRL(cents)
  return `${currency} ${formatBRL(cents).replace('R$ ', '')}`
}

export interface CatalogPriceSummary {
  total: number
  withPrice: number
  stale: number
  aging: number
  oldestIso: string | null
  newestIso: string | null
  newestDaysAgo: number | null
}

/** Resumo calculado sempre a partir dos dados da API; nada de datas fixas na interface. */
export function summarizePrices(response: CatalogResponse, now: Date = new Date()): CatalogPriceSummary {
  let withPrice = 0
  let stale = 0
  let aging = 0
  let oldest: { iso: string; time: number } | null = null
  let newest: { iso: string; time: number } | null = null
  for (const component of response.components) {
    const price = componentPrice(component)
    if (!price) continue
    withPrice += 1
    if (price.freshness === 'stale') stale += 1
    if (price.freshness === 'aging') aging += 1
    const date = parseIsoDate(price.observedIso)
    if (date && price.observedIso) {
      if (!oldest || date.getTime() < oldest.time) oldest = { iso: price.observedIso, time: date.getTime() }
      if (!newest || date.getTime() > newest.time) newest = { iso: price.observedIso, time: date.getTime() }
    }
  }
  return {
    total: response.components.length,
    withPrice,
    stale,
    aging,
    oldestIso: oldest?.iso ?? null,
    newestIso: newest?.iso ?? null,
    newestDaysAgo: daysSince(newest?.iso ?? null, now),
  }
}
