/** Leitura e escrita de query string sem espalhar parsing pelas páginas. */

export function readInt(params: URLSearchParams, key: string, fallback: number | null = null): number | null {
  const raw = params.get(key)
  if (raw === null || raw === '') return fallback
  if (!/^\d+$/.test(raw)) return fallback
  const value = Number.parseInt(raw, 10)
  return Number.isSafeInteger(value) ? value : fallback
}

export function readPage(params: URLSearchParams, key: string): number {
  const value = readInt(params, key, 1)
  return value !== null && value >= 1 ? value : 1
}

/** Lista separada por vírgula, preservando ordem e ignorando itens vazios. */
export function readIds(params: URLSearchParams, key: string): string[] {
  const raw = params.get(key)
  if (!raw) return []
  return raw
    .split(',')
    .map((part) => part.trim())
    .filter((part) => part.length > 0)
}

/** Como a pessoa vai comprar e usar o PC. `pix` e `safe` mudam a oferta de cada peça; `work`, só quais PCs se destacam. */
export interface Buying {
  /** `?pagar=pix` */
  pix: boolean
  /** `?modo=seguro`: só peças vendidas pela própria loja ou por loja oficial. */
  safe: boolean
  /** `?uso=trabalho`: escolhe as opções sem dar valor à placa de vídeo. */
  work: boolean
}

export const DEFAULT_BUYING: Buying = { pix: false, safe: false, work: false }

export function sameBuying(a: Buying, b: Buying): boolean {
  return a.pix === b.pix && a.safe === b.safe && a.work === b.work
}

export function readBuying(params: URLSearchParams): Buying {
  return { pix: params.get('pagar') === 'pix', safe: params.get('modo') === 'seguro', work: params.get('uso') === 'trabalho' }
}

export function buyingParams(buying: Buying): Record<'pagar' | 'modo' | 'uso', string | null> {
  return { pagar: buying.pix ? 'pix' : null, modo: buying.safe ? 'seguro' : null, uso: buying.work ? 'trabalho' : null }
}

/** Caminho de `/montar/orcamento` com orçamento, peças fixadas e peças já tenho opcionais. */
export function recommendPath(budgetCents: number | null, mustUseExisting: readonly string[] = [], ownedComponentIds: readonly string[] = [], buying: Buying = DEFAULT_BUYING): string {
  const params = new URLSearchParams()
  if (budgetCents !== null) params.set('orcamento', String(budgetCents))
  if (mustUseExisting.length > 0) params.set('pecas', mustUseExisting.join(','))
  if (ownedComponentIds.length > 0) params.set('ja_tenho', ownedComponentIds.join(','))
  for (const [key, value] of Object.entries(buyingParams(buying))) if (value !== null) params.set(key, value)
  const qs = params.toString()
  return `/montar/orcamento${qs ? `?${qs}` : ''}`
}

/** Caminho da lista com exatamente estas peças: `pecas` a comprar e `ja_tenho` as que a pessoa já tem. */
export function listPath(toBuy: readonly string[], ownedComponentIds: readonly string[] = [], budgetCents: number | null = null, buying: Buying = DEFAULT_BUYING): string {
  return recommendPath(budgetCents, toBuy, ownedComponentIds, buying).replace('/montar/orcamento', '/montar/lista')
}

export type ParamUpdates = Record<string, string | number | null | undefined>

/** Aplica alterações a uma cópia dos parâmetros; `null`/`undefined`/'' removem a chave. */
export function withParams(current: URLSearchParams, updates: ParamUpdates): URLSearchParams {
  const next = new URLSearchParams(current)
  for (const [key, value] of Object.entries(updates)) {
    if (value === null || value === undefined || value === '') next.delete(key)
    else next.set(key, String(value))
  }
  return next
}
