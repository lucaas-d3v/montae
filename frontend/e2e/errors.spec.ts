import { expect, test } from './fixtures.ts'
import { APP_WITHOUT_CATALOG } from './helpers.ts'

test.describe('Backend real sem catálogo', () => {
  test('catálogo indisponível é explicado, sem expor o caminho do servidor', async ({ page }) => {
    await page.goto(`${APP_WITHOUT_CATALOG}/catalogo`)
    await expect(page.getByRole('heading', { name: 'Catálogo indisponível' })).toBeVisible()
    await expect(page.getByText(/nonexistent/)).toHaveCount(0)
    await page.getByRole('button', { name: 'Detalhes técnicos' }).click()
    await expect(page.getByText(/nonexistent/)).toBeVisible()
  })

  test('recomendação responde NO_CONFIG_MATCH com a mensagem do contrato', async ({ page }) => {
    await page.goto(`${APP_WITHOUT_CATALOG}/montar/orcamento?orcamento=300000`)
    await expect(page.getByText('Nenhuma configuração pôde ser gerada')).toBeVisible()
    await expect(page.getByText('Não foi possível gerar nenhuma configuração com o catálogo atual.')).toBeVisible()
    await expect(page.getByRole('link', { name: 'Ver o catálogo' })).toBeVisible()
  })

  test('início e peças seguem utilizáveis', async ({ page }) => {
    await page.goto(`${APP_WITHOUT_CATALOG}/`)
    await expect(page.getByText(/catálogo está indisponível/)).toBeVisible()
    await page.goto(`${APP_WITHOUT_CATALOG}/montar/pecas`)
    await expect(page.getByRole('heading', { name: 'Catálogo indisponível' })).toBeVisible()
    await expect(page.getByRole('complementary', { name: 'Bancada de montagem' })).toBeVisible()
  })
})

test.describe('Falhas de comunicação (respostas interceptadas só neste teste)', () => {
  const RECOMMEND = '**/api/v1/mount/recommend*'
  const CATALOG = '**/api/v1/catalog/components'

  test('erro de rede mostra o que houve e recupera com nova tentativa', async ({ page }) => {
    await page.route(RECOMMEND, (route) => route.abort('connectionrefused'))
    await page.goto('/montar/orcamento?orcamento=300000')
    await expect(page.getByText('Não conseguimos falar com o servidor do Montaê')).toBeVisible()
    await page.unroute(RECOMMEND)
    await page.getByRole('button', { name: 'Tentar novamente' }).click()
    await expect(page.getByRole('heading', { name: /Cabem no orçamento/ })).toBeVisible()
  })

  test('sem conexão, diz isso e recupera ao voltar', async ({ page, context }) => {
    await page.goto('/montar/orcamento')
    await expect(page.getByLabel('Quanto você pretende gastar?')).toBeVisible()
    await context.setOffline(true)
    await page.getByLabel('Quanto você pretende gastar?').fill('2.500')
    await page.getByRole('button', { name: 'Montar meu PC' }).click()
    await expect(page.getByText('Você está sem conexão')).toBeVisible()
    await context.setOffline(false)
    await page.getByRole('button', { name: 'Tentar novamente' }).click()
    await expect(page.getByRole('heading', { name: /Cabem no orçamento/ })).toBeVisible()
  })

  test('500 em texto puro não quebra a página', async ({ page }) => {
    await page.route(RECOMMEND, (route) => route.fulfill({ status: 500, contentType: 'text/plain', body: 'Internal Server Error' }))
    await page.goto('/montar/orcamento?orcamento=300000')
    await expect(page.getByText('O motor encontrou um erro interno')).toBeVisible()
    await expect(page.getByRole('button', { name: 'Tentar novamente' })).toBeVisible()
    await expect(page.getByRole('heading', { name: 'Seu PC pelo valor que você tem' })).toBeVisible()
  })

  test('JSON inválido e resposta fora do contrato viram erro controlado', async ({ page }) => {
    await page.route(RECOMMEND, (route) => route.fulfill({ status: 200, contentType: 'application/json', body: '{quebrado' }))
    await page.goto('/montar/orcamento?orcamento=300000')
    await expect(page.getByText('O servidor respondeu de forma inesperada')).toBeVisible()

    await page.unroute(RECOMMEND)
    await page.route(RECOMMEND, (route) => route.fulfill({ status: 200, contentType: 'application/json', body: JSON.stringify({ configs: [{ compatibility: 'talvez' }] }) }))
    await page.goto('/montar/orcamento?orcamento=200000')
    await expect(page.getByText('O servidor respondeu de forma inesperada')).toBeVisible()
  })

  test('erro de validação do backend aponta o campo', async ({ page }) => {
    const details = JSON.stringify([{ type: 'greater_than_equal', loc: ['body', 'budget_cents'], msg: 'Input should be greater than or equal to 0', input: -1 }])
    await page.route(RECOMMEND, (route) => route.fulfill({ status: 422, contentType: 'application/json', body: JSON.stringify({ error_code: 'VALIDATION_ERROR', message: 'Requisição inválida.', details }) }))
    await page.goto('/montar/orcamento?orcamento=300000')
    await expect(page.getByText('Informe um valor maior ou igual a zero.')).toBeVisible()
    await expect(page.getByLabel('Quanto você pretende gastar?')).toHaveAttribute('aria-invalid', 'true')
  })

  test('catálogo fora do ar: páginas seguem navegáveis e a bancada explica', async ({ page }) => {
    await page.route(CATALOG, (route) => route.abort('connectionrefused'))
    await page.goto('/catalogo')
    await expect(page.getByText('Não conseguimos falar com o servidor do Montaê').first()).toBeVisible()
    await expect(page.getByRole('complementary', { name: 'Bancada de montagem' }).getByText(/Não foi possível carregar o catálogo/)).toBeVisible()
    await page.getByRole('link', { name: 'Como funciona' }).first().click()
    await expect(page.getByRole('heading', { level: 1, name: 'Como o Montaê funciona' })).toBeVisible()
  })

  test('o carregamento não bloqueia a navegação', async ({ page }) => {
    await page.route(RECOMMEND, async (route) => {
      await new Promise((resolve) => setTimeout(resolve, 1_500))
      await route.continue()
    })
    await page.goto('/montar/orcamento?orcamento=300000')
    await expect(page.getByRole('status', { name: 'Consultando o motor' })).toBeVisible()
    await page.getByRole('navigation', { name: 'Navegação principal' }).getByRole('link', { name: 'Catálogo' }).click()
    await expect(page.getByRole('heading', { level: 1, name: 'Peças e preços' })).toBeVisible()
  })
})
