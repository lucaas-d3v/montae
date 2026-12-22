import { expect, test, type Page } from '@playwright/test'
import { collectPageErrors, count } from '../e2e/helpers.ts'

/** Registra as chamadas à API: todas precisam ir à própria origem e responder com sucesso. */
function collectApiCalls(page: Page): Array<{ url: URL; status: number }> {
  const calls: Array<{ url: URL; status: number }> = []
  page.on('response', (response) => {
    const url = new URL(response.url())
    if (url.pathname.startsWith('/api/') || url.pathname === '/health') calls.push({ url, status: response.status() })
  })
  return calls
}

function expectSameOriginSuccess(calls: Array<{ url: URL; status: number }>, origin: string, path: string): void {
  expect(calls.map((call) => call.url.pathname)).toContain(path)
  for (const call of calls) {
    expect(call.url.origin).toBe(origin)
    expect(call.status).toBeLessThan(400)
  }
}

test('iniciar com orçamento: da home ao resultado do motor, pelo Nginx', async ({ page, request, baseURL }) => {
  const errors = collectPageErrors(page)
  const calls = collectApiCalls(page)
  const response = await request.post('/api/v1/mount/recommend', { data: { budget_cents: 500_000 } })
  expect(response.ok()).toBe(true)
  const real = (await response.json()) as { configs_pagination: { total: number }; review_candidates_pagination: { total: number } }

  await page.goto('/')
  await page.getByLabel('Quanto você pretende gastar?').fill('5.000')
  await page.getByRole('button', { name: 'Montar meu PC' }).click()

  await expect(page).toHaveURL(/\/montar\/orcamento\?orcamento=500000$/)
  const recommended = page.getByRole('region', { name: /Cabem no orçamento/ })
  await expect(recommended.getByRole('heading', { name: /Cabem no orçamento/ })).toContainText(count(real.configs_pagination.total))
  const review = page.getByRole('region', { name: /Com ressalva/ })
  await expect(review.getByRole('heading', { name: /Com ressalva/ })).toContainText(count(real.review_candidates_pagination.total))

  // O link direto passa pelo fallback do Nginx, não pelo roteador já carregado.
  await page.reload()
  await expect(recommended.getByRole('heading', { name: /Cabem no orçamento/ })).toContainText(count(real.configs_pagination.total))

  expectSameOriginSuccess(calls, new URL(baseURL ?? '').origin, '/api/v1/mount/recommend')
  expect(errors).toEqual([])
})

test('iniciar com peças: da home à bancada, pelo Nginx', async ({ page, baseURL }) => {
  const errors = collectPageErrors(page)
  const calls = collectApiCalls(page)
  const bench = page.getByRole('complementary', { name: 'Bancada de montagem' })

  await page.goto('/')
  await page.getByRole('link', { name: 'Começar com peças' }).click()
  await expect(page).toHaveURL(/\/montar\/pecas/)

  const add = page.getByRole('button', { name: /^Adicionar à bancada: / }).first()
  const name = ((await add.getAttribute('aria-label')) ?? '').replace('Adicionar à bancada: ', '')
  await add.click()
  await expect(bench.getByText('1/8 peças')).toBeVisible()
  await expect(bench.getByRole('link', { name })).toBeVisible()

  await page.reload()
  await expect(bench.getByText('1/8 peças')).toBeVisible()
  await expect(bench.getByRole('link', { name })).toBeVisible()

  expectSameOriginSuccess(calls, new URL(baseURL ?? '').origin, '/api/v1/catalog/components')
  expect(errors).toEqual([])
})
