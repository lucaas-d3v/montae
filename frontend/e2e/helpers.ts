import { expect, type APIRequestContext, type Page } from '@playwright/test'

export const BACKEND = process.env['E2E_BACKEND'] ?? 'http://127.0.0.1:18080'
export const APP_WITHOUT_CATALOG = process.env['E2E_APP_WITHOUT_CATALOG'] ?? 'http://127.0.0.1:14174'

export interface PageInfo {
  total: number
}

export interface RecommendSummary {
  picks: Array<{ kind: string; config: { id: string; total_price_cents: number | null; owned_component_ids?: string[]; cpu: { id: string; short_name: string }; kit: { component_ids: string[]; risks: string[] } | null } }>
  cheapest_within_budget: { id: string; total_price_cents: number | null; kit: { risks: string[] } | null } | null
  cheapest_available: { total_price_cents: number | null; owned_component_ids?: string[] } | null
  configs: Array<{
    id: string
    total_price_cents: number | null
    compatibility: string
    owned_component_ids?: string[]
    cpu: { id: string; name: string; short_name: string }
    gpu: { id: string; name: string; short_name: string } | null
    psu_assessment: { required_watts: number; psu_watts: number | null; method: string }
    compatibility_checks: Array<{ code: string; reason: string }>
  }>
  configs_pagination: PageInfo
  review_candidates: Array<{ review_reasons: Array<{ message: string }> }>
  review_candidates_pagination: PageInfo
  explanation: string | null
}

/** Consulta o backend de teste, no mesmo instante de referência da tela; nenhuma contagem é fixada no teste. */
export async function realRecommend(
  request: APIRequestContext,
  budgetCents: number,
  pageSize = 10,
  pins?: { mustUseExisting?: string[]; ownedComponentIds?: string[] },
): Promise<RecommendSummary> {
  const data: Record<string, unknown> = { budget_cents: budgetCents }
  if (pins?.mustUseExisting && pins.mustUseExisting.length > 0) data['must_use_existing'] = pins.mustUseExisting
  if (pins?.ownedComponentIds && pins.ownedComponentIds.length > 0) data['owned_component_ids'] = pins.ownedComponentIds
  const response = await request.post(`${BACKEND}/api/v1/mount/recommend?config_page_size=${pageSize}&review_page_size=${pageSize}`, { data })
  expect(response.ok()).toBe(true)
  return (await response.json()) as RecommendSummary
}

/** Formatação pt-BR de centavos, como a tela mostra (sem fixar o prefixo). */
export function brl(cents: number): string {
  return (cents / 100).toLocaleString('pt-BR', { minimumFractionDigits: 2 })
}

export interface RealComponent {
  id: string
  name: string
  short_name: string
  component_type: string
  socket: string | null
  price_cents: number | null
  price_in_stock: boolean | null
  build_status: string | null
  pix_price_id: string | null
  prices: Array<{ id: string; store: string; url: string | null; price_cents: number; pix_price_cents: number | null; in_stock: boolean | null; origin: string | null; sold_by: string | null }>
}

export async function realCatalog(request: APIRequestContext): Promise<{ components: RealComponent[]; kits: { prices: RealComponent['prices'] }[]; catalog: { component_count: number; max_price_age_days: number } }> {
  const response = await request.get(`${BACKEND}/api/v1/catalog/components`)
  expect(response.ok()).toBe(true)
  return (await response.json()) as { components: RealComponent[]; kits: { prices: RealComponent['prices'] }[]; catalog: { component_count: number; max_price_age_days: number } }
}

export function count(value: number): string {
  return value.toLocaleString('pt-BR')
}

export async function expectNoHorizontalOverflow(page: Page): Promise<void> {
  const overflow = await page.evaluate(() => document.documentElement.scrollWidth - document.documentElement.clientWidth)
  expect(overflow, 'rolagem horizontal involuntária').toBeLessThanOrEqual(0)
}

/** Falha o teste em erro de console ou exceção não tratada na página. */
export function collectPageErrors(page: Page): string[] {
  const errors: string[] = []
  page.on('pageerror', (error) => errors.push(`exceção: ${error.message}`))
  page.on('console', (message) => {
    if (message.type() === 'error') errors.push(`console: ${message.text()}`)
  })
  return errors
}

/** A folha da opção aberta (ou do PC mais barato, quando nada cabe no valor). */
export function sheet(page: Page) {
  return page.getByRole('article', { name: /^O (melhor PC|PC mais barato|PC mais em conta|PC equilibrado)/ })
}

/** Abre a lista completa, que fica recolhida abaixo das opções. */
export async function showAll(page: Page): Promise<void> {
  await page.getByRole('button', { name: /^Ver (todas as|a montagem|outras)/ }).click()
}
