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

/** Caminho de `/montar/orcamento` com orçamento, peças fixadas e peças já tenho opcionais. */
export function recommendPath(budgetCents: number | null, mustUseExisting: readonly string[] = [], ownedComponentIds: readonly string[] = [], payWithPix = false): string {
  const params = new URLSearchParams()
  if (budgetCents !== null) params.set('orcamento', String(budgetCents))
  if (mustUseExisting.length > 0) params.set('pecas', mustUseExisting.join(','))
  if (ownedComponentIds.length > 0) params.set('ja_tenho', ownedComponentIds.join(','))
  if (payWithPix) params.set('pagar', 'pix')
  const qs = params.toString()
  return `/montar/orcamento${qs ? `?${qs}` : ''}`
}

/** Caminho da lista com exatamente estas peças: `pecas` a comprar e `ja_tenho` as que a pessoa já tem. */
export function listPath(toBuy: readonly string[], ownedComponentIds: readonly string[] = [], budgetCents: number | null = null, payWithPix = false): string {
  return recommendPath(budgetCents, toBuy, ownedComponentIds, payWithPix).replace('/montar/orcamento', '/montar/lista')
}

/** `?pagar=pix`: a pessoa vai pagar no PIX. */
export function readPix(params: URLSearchParams): boolean {
  return params.get('pagar') === 'pix'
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
