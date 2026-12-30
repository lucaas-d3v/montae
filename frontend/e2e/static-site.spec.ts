import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { expect, test } from './fixtures.ts'
import { GUIDE_INDEX, UNLISTED_PAGES, appPages, searchPages, type GuidesData } from '../guides/render.ts'
import { collectPageErrors, realCatalog, realRecommend, sheet } from './helpers.ts'
import { API_GATEWAY, SITE_ORIGIN, SLEEPY_SITE_ORIGIN, WAKE_MS } from './static-host.ts'

const data = JSON.parse(readFileSync(join(import.meta.dirname, '../test-data/guides.json'), 'utf8')) as GuidesData

// O clique na loja é real até a porta da loja: nada além desta máquina resolve, então nenhum anúncio é visitado.
test.use({ launchOptions: { args: ['--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1, EXCLUDE localhost'] } })

/** O contador não é visitado: a resposta é forjada aqui, e só chega se a CSP do guia deixar a imagem carregar. */
const counted: URL[] = []
test.beforeEach(async ({ context }) => {
  counted.length = 0
  await context.route('https://montae-e2e.goatcounter.com/**', async (route) => {
    counted.push(new URL(route.request().url()))
    await route.fulfill({ contentType: 'image/gif', body: Buffer.from('R0lGODlhAQABAAAAACH5BAEKAAEALAAAAAABAAEAAAICTAEAOw==', 'base64') })
  })
})

test.describe('Site estático em outra origem, com a CSP do guia', () => {
  test.use({ baseURL: SITE_ORIGIN })

  test('monta por orçamento pela API em outra origem e sai para a loja', async ({ page, request, context }) => {
    const errors = collectPageErrors(page)
    const real = await realRecommend(request, 500_000)
    const best = real.picks[real.picks.length - 1]
    const answered = page.waitForResponse((response) => response.request().method() === 'POST' && response.url().startsWith(`${API_GATEWAY}/api/v1/mount/recommend`))

    const home = await page.goto('/')
    expect(home?.headers()['content-security-policy']).toContain(`connect-src ${API_GATEWAY};`)
    await page.getByLabel('Quanto você pretende gastar?').fill('5.000')
    await page.getByRole('button', { name: 'Montar meu PC' }).click()
    await expect(sheet(page).getByRole('link', { name: best?.config.cpu.short_name, exact: true })).toBeVisible()
    expect((await answered).headers()['access-control-allow-origin']).toBe(SITE_ORIGIN)

    const store = sheet(page).getByRole('link', { name: /visto na / }).first()
    const href = (await store.getAttribute('href')) ?? ''
    expect(href).toMatch(new RegExp(`^${API_GATEWAY}/r/`))
    const left = context.waitForEvent('request', (sent) => sent.redirectedFrom()?.url() === href)
    await store.click()
    const { components, kits } = await realCatalog(request)
    const offer = [...components, ...kits].flatMap((owner) => owner.prices).find((price) => href.endsWith(`/r/${price.id}`))
    expect((await left).url()).toBe(offer?.url)
    expect(errors).toEqual([])
  })

  test('sem CORS liberado, o navegador recusa a API', async ({ page }) => {
    // Prova que o teste acima depende do CORS: o app do guia, aberto por uma origem que a API não conhece.
    await page.goto(SITE_ORIGIN.replace('127.0.0.1', 'localhost') + '/montar/orcamento?orcamento=500000')
    await expect(page.getByText('Não conseguimos falar com o servidor do Montaê')).toBeVisible()
  })

  test('todo guia e toda página do app abrem sem .html, com o próprio título e endereço', async ({ request }) => {
    const guides = searchPages(data)
    const expected = [GUIDE_INDEX, ...guides.map((guide) => ({ path: `/${guide.slug}`, title: guide.title })), ...appPages(data)]
    expect(expected.length).toBeGreaterThan(20)
    await Promise.all(
      expected.map(async ({ path, title }) => {
        const response = await request.get(path)
        expect(response.status(), path).toBe(200)
        const html = await response.text()
        expect(html, path).toContain(`<title>${title} · Montaê</title>`)
        expect(html, path).toContain(`<link rel="canonical" href="${SITE_ORIGIN}${path}" />`)
      }),
    )
  })

  test('guia: abre com a CSP, os botões vão à API e os links voltam ao app', async ({ page, request }) => {
    const errors = collectPageErrors(page)
    // Ler o guia já acorda a API, para o botão da loja não esperar.
    const woken = page.waitForResponse(`${API_GATEWAY}/health`)
    await page.goto('/pc-ate-4000-reais')
    expect((await woken).status()).toBe(200)
    await expect(page.getByRole('heading', { level: 1, name: /^PC até R\$ 4\.000/ })).toBeVisible()
    const stores = page.getByRole('link', { name: /visto na / })
    await expect(stores).toHaveCount(data.budgets.find((budget) => budget.budgetCents === 400_000)?.build.parts.length ?? 0)
    for (const store of await stores.all()) {
      const href = (await store.getAttribute('href')) ?? ''
      expect(href).toMatch(new RegExp(`^${API_GATEWAY}/r/`))
      expect((await request.get(href, { maxRedirects: 0 })).status(), href).toBe(302)
    }
    await page.locator('.parts .name a').first().click()
    await expect(page.getByRole('heading', { name: 'Onde comprar' })).toBeVisible()
    expect(errors).toEqual([])
  })

  test('conta visitas, montagem e ida à loja sem levar orçamento nem peças', async ({ page }) => {
    const errors = collectPageErrors(page)
    await page.goto('/montar/orcamento?orcamento=300000&utm_source=tiktok&utm_campaign=pc-barato')
    const store = sheet(page).getByRole('link', { name: /visto na / }).first()
    await store.click()
    const paths = () => counted.map((url) => url.searchParams.get('p'))
    // A saída diz loja, tela, categoria e posição: só valores de listas fixas, nunca o orçamento ou a peça.
    await expect.poll(paths).toEqual(['/montar/orcamento', expect.stringMatching(/^montagem\/ate-\d+\/economico\/jogos$/), expect.stringMatching(/^ir-para-loja\/[a-z]+\/folha\/[a-z]+\/\d{1,2}$/)])
    expect(counted[0]?.searchParams.get('q')).toBe('utm_source=tiktok&utm_campaign=pc-barato')
    expect(counted.map(String).join()).not.toContain('300000')

    await page.goto('/privacidade')
    await expect(page.getByRole('heading', { name: 'Como contamos as visitas' })).toBeVisible()
    // A visita anterior chega depois da tela pronta; zerar antes dela a somaria à próxima página.
    await expect.poll(() => paths().at(-1)).toBe('/privacidade')
    counted.length = 0
    await page.goto('/pc-ate-3000-reais')
    await expect.poll(paths).toEqual(['/pc-ate-3000-reais'])
    expect(errors).toEqual([])
  })

  test('rota fora do sitemap responde 200, com query string e barra no final', async ({ request }) => {
    for (const { path } of UNLISTED_PAGES) {
      for (const suffix of ['', '/', '?orcamento=300000']) expect((await request.get(path + suffix)).status(), path + suffix).toBe(200)
    }
    expect((await request.get('/catalogo/')).status()).toBe(200)
  })

  test('endereço que não existe é 404 de verdade, e o app mostra a tela sem passar pelo início', async ({ page }) => {
    await page.addInitScript(() => {
      const seen: string[] = []
      Object.assign(window, { seen })
      new MutationObserver(() => {
        const heading = document.querySelector('h1')?.textContent
        if (heading && heading !== seen.at(-1)) seen.push(heading)
      }).observe(document, { childList: true, subtree: true })
    })
    const errors = collectPageErrors(page)
    const response = await page.goto('/nao-existe')
    expect(response?.status()).toBe(404)
    await expect(page.getByRole('heading', { name: 'Esta página não existe' })).toBeVisible()
    await expect(page).toHaveTitle('Página não encontrada · Montaê')
    expect(await page.evaluate(() => (window as unknown as { seen: string[] }).seen)).toEqual(['Página não encontrada'])
    expect(errors.filter((error) => !/^console: Failed to load resource: .*404/.test(error))).toEqual([])

    expect((await page.goto('/catalogo/id-inexistente'))?.status()).toBe(404)
    await expect(page.getByRole('heading', { name: 'Componente não encontrado' })).toBeVisible()
    await expect(page).toHaveTitle('Peça não encontrada · Montaê')
    await page.getByRole('link', { name: 'Montar pelo meu valor' }).click()
    await expect(page).toHaveURL(/\/montar\/orcamento$/)
  })

  test.describe('sem JavaScript', () => {
    test.use({ javaScriptEnabled: false, viewport: { width: 360, height: 740 } })

    test('a página 404 mostra o caminho de volta, e todo link dela abre', async ({ page, request }) => {
      await page.goto('/catalogo/id-inexistente')
      await expect(page.getByRole('heading', { level: 1, name: 'Esta página não existe' })).toBeVisible()
      const links = await page.getByRole('link').all()
      expect(links.length).toBeGreaterThan(10)
      for (const link of links) {
        await expect(link).toBeVisible()
        const href = (await link.getAttribute('href')) ?? ''
        expect((await request.get(href)).status(), href).toBe(200)
      }
      expect((await page.locator('main').boundingBox())?.width).toBeLessThanOrEqual(360)
    })
  })

  test('robots.txt e sitemap usam o endereço do site', async ({ request }) => {
    expect(await (await request.get('/robots.txt')).text()).toBe(`User-agent: *\nDisallow: /r/\nDisallow: /api/\nAllow: /api/v1/catalog/\n\nSitemap: ${SITE_ORIGIN}/sitemap.xml\n`)
    const sitemap = await (await request.get('/sitemap.xml')).text()
    const urls = [...sitemap.matchAll(/<loc>([^<]+)<\/loc>/g)].map((match) => match[1] ?? '')
    expect(urls.length).toBe(['/', GUIDE_INDEX.path].length + searchPages(data).length + appPages(data).length)
    for (const url of urls) expect(url.startsWith(`${SITE_ORIGIN}/`), url).toBe(true)
  })
})

test('API dormindo por 40 s: a home abre na hora, o aviso surge em 3 s e a montagem conclui', async ({ page, request }) => {
  test.setTimeout(WAKE_MS + 60_000)
  await request.post(`${API_GATEWAY}/__dormir`)
  const errors = collectPageErrors(page)
  const start = Date.now()
  await page.goto(SLEEPY_SITE_ORIGIN)
  await expect(page.getByRole('heading', { level: 1, name: 'O melhor PC que cabe no seu bolso' })).toBeVisible()
  await expect(page.getByLabel('Quanto você pretende gastar?')).toBeEditable()
  expect(Date.now() - start, 'a home não espera a API').toBeLessThan(3_000)

  await page.getByLabel('Quanto você pretende gastar?').fill('5.000')
  await page.getByRole('button', { name: 'Montar meu PC' }).click()
  const clicked = Date.now()
  const notice = page.getByText('Acordando o servidor')
  await expect(page.getByRole('status', { name: 'Montando as opções' })).toBeVisible()
  await expect(notice).toHaveCount(0)
  await expect(notice).toBeVisible()
  const waited = Date.now() - clicked
  expect(waited).toBeGreaterThan(2_500)
  expect(waited).toBeLessThan(5_000)

  await expect(sheet(page)).toBeVisible({ timeout: WAKE_MS + 15_000 })
  expect(Date.now() - start, 'a API dormiu mesmo').toBeGreaterThanOrEqual(WAKE_MS)
  await expect(notice).toHaveCount(0)
  expect(errors).toEqual([])
})
