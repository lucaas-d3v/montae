import type { CatalogResponse, ComponentOut, Currency, PriceOut } from '../../api/dto'
import { daysSince, parseIsoDate } from '../../lib/dates'
import { formatBRL } from '../../lib/money'
import type { Tone } from '../../lib/labels'

const DAY_MS = 86_400_000

/**
 * - `registered`: preço registrado dentro da janela de freshness informada pela API.
 * - `stale`: mais antigo que `catalog.max_price_age_days`.
 * - `unavailable`: a oferta foi registrada explicitamente como fora de estoque.
 * - `none`: não há preço.
 */
export type PriceState = 'registered' | 'stale' | 'unavailable' | 'none'

export const PRICE_STATE_LABELS: Record<PriceState, { label: string; tone: Tone }> = {
  registered: { label: 'Preço registrado', tone: 'neutral' },
  stale: { label: 'Preço desatualizado', tone: 'warning' },
  unavailable: { label: 'Oferta indisponível', tone: 'error' },
  none: { label: 'Sem preço registrado', tone: 'neutral' },
}

/** Mesma definição do backend: `agora - observado > janela`. A janela vem da API, nunca do código. */
export function isPriceStale(observedIso: string | null, maxAgeDays: number, now: Date = new Date()): boolean {
  const observed = parseIsoDate(observedIso)
  if (!observed) return false
  return now.getTime() - observed.getTime() > maxAgeDays * DAY_MS
}

export function priceStateOf(
  price: { observedIso: string | null; inStock: boolean | null } | null,
  maxAgeDays: number,
  now: Date = new Date(),
): PriceState {
  if (!price) return 'none'
  if (price.inStock === false) return 'unavailable'
  return isPriceStale(price.observedIso, maxAgeDays, now) ? 'stale' : 'registered'
}

export interface ComponentPrice {
  cents: number
  currency: Currency
  store: string | null
  url: string | null
  observedIso: string | null
  inStock: boolean | null
  note: string | null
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
  }
}

/** Preço utilizável em somas em BRL. Outras moedas nunca são convertidas. */
export function comparablePriceCents(component: ComponentOut): number | null {
  return component.price_currency === 'BRL' ? component.price_cents : null
}

export function offerPrice(offer: PriceOut): { observedIso: string; inStock: boolean | null } {
  return { observedIso: offer.last_updated_iso8601, inStock: offer.in_stock }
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
  oldestIso: string | null
  newestIso: string | null
  newestDaysAgo: number | null
}

/** Resumo calculado sempre a partir dos dados da API; nada de datas fixas na interface. */
export function summarizePrices(response: CatalogResponse, now: Date = new Date()): CatalogPriceSummary {
  let withPrice = 0
  let stale = 0
  let oldest: { iso: string; time: number } | null = null
  let newest: { iso: string; time: number } | null = null
  for (const component of response.components) {
    const price = componentPrice(component)
    if (!price) continue
    withPrice += 1
    if (isPriceStale(price.observedIso, response.catalog.max_price_age_days, now)) stale += 1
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
    oldestIso: oldest?.iso ?? null,
    newestIso: newest?.iso ?? null,
    newestDaysAgo: daysSince(newest?.iso ?? null, now),
  }
}
