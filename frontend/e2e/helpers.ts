import { expect, type APIRequestContext, type Page } from '@playwright/test'

export const BACKEND = 'http://127.0.0.1:18080'
export const APP_WITHOUT_CATALOG = 'http://127.0.0.1:14174'

export interface PageInfo {
  total: number
}

export interface RecommendSummary {
  picks: Array<{ kind: string; config: { id: string; total_price_cents: number | null; cpu: { id: string; short_name: string } } }>
  cheapest_available: { total_price_cents: number | null } | null
  configs: Array<{
    id: string
    total_price_cents: number | null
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
export async function realRecommend(request: APIRequestContext, budgetCents: number, pageSize = 10): Promise<RecommendSummary> {
  const response = await request.post(`${BACKEND}/api/v1/mount/recommend?config_page_size=${pageSize}&review_page_size=${pageSize}`, { data: { budget_cents: budgetCents } })
  expect(response.ok()).toBe(true)
  return (await response.json()) as RecommendSummary
}

export interface RealComponent {
  id: string
  name: string
  short_name: string
  component_type: string
  socket: string | null
  price_cents: number | null
  price_in_stock: boolean | null
  prices: Array<{ id: string; store: string; url: string | null; price_cents: number; in_stock: boolean | null; origin: string | null }>
}

export async function realCatalog(request: APIRequestContext): Promise<{ components: RealComponent[]; catalog: { component_count: number; max_price_age_days: number } }> {
  const response = await request.get(`${BACKEND}/api/v1/catalog/components`)
  expect(response.ok()).toBe(true)
  return (await response.json()) as { components: RealComponent[]; catalog: { component_count: number; max_price_age_days: number } }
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
  return page.getByRole('article', { name: /^O (melhor PC|PC mais barato|PC equilibrado)/ })
}

/** Abre a lista completa, que fica recolhida abaixo das opções. */
export async function showAll(page: Page): Promise<void> {
  await page.getByRole('button', { name: /^Ver (todas as|a montagem|outras)/ }).click()
}
