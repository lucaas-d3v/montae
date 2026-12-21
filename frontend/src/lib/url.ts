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

/** Lista de ids separados por vírgula, sem vazios nem repetidos. */
export function readIds(params: URLSearchParams, key: string): string[] {
  return [...new Set((params.get(key) ?? '').split(',').map((id) => id.trim()).filter(Boolean))]
}

/** Endereço da consulta por orçamento, com as peças obrigatórias quando há alguma. */
export function recommendPath(budgetCents: number | null, pins: string[] = [], configId?: string): string {
  const query = withParams(new URLSearchParams(), { orcamento: budgetCents, pecas: pins.join(','), config: configId }).toString()
  return query ? `/montar/orcamento?${query}` : '/montar/orcamento'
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
