import type { Page } from '@playwright/test'
import { expect, test } from './fixtures.ts'
import { collectPageErrors, expectNoHorizontalOverflow, realCatalog, sheet } from './helpers.ts'
import { SITE_ORIGIN } from './static-host.ts'

/** O HTML que o build deixa em cada página: sozinho, sem JavaScript, e na passagem para o React. */
test.use({ baseURL: SITE_ORIGIN, launchOptions: { args: ['--host-resolver-rules=MAP * ~NOTFOUND, EXCLUDE 127.0.0.1, EXCLUDE localhost'] } })

// O contador de visitas não é visitado: sem resposta, o navegador registraria um erro no console.
test.beforeEach(({ context }) => context.route('https://montae-e2e.goatcounter.com/**', (route) => route.fulfill({ status: 204 })))

const PART = '/catalogo/cpu-amd-ryzen-5-5500'

const PAGES = [
  ['/', 'O melhor PC que cabe no seu bolso', '/como-funciona'],
  ['/montar/orcamento', 'Seu PC pelo valor que você tem', '/pc-ate-3000-reais'],
  ['/montar/pecas', 'Montar por peças', PART],
  ['/catalogo', 'Peças e preços', PART],
  [PART, 'Ryzen 5 5500', '/placa-mae-para-ryzen-5-5500'],
  ['/como-funciona', 'Como o Montaê funciona', '/afiliados'],
  ['/contato', 'Contato', '/privacidade'],
  ['/privacidade', 'Privacidade', '/afiliados'],
  ['/afiliados', 'Aviso de afiliados', '/como-funciona'],
  ['/guias', 'Guias para montar seu PC', '/pc-ate-2000-reais'],
  ['/pc-ate-3000-reais', /^PC até R\$ 3\.000/, '/guias'],
] as const

test.describe('sem JavaScript', () => {
  test.use({ javaScriptEnabled: false, viewport: { width: 360, height: 740 } })

  for (const [path, title, next] of PAGES) {
    test(`${path} mostra título, texto e links, com estilo, em 360 px`, async ({ page, request }) => {
      await page.goto(path)
      await expect(page.getByRole('heading', { level: 1, name: title })).toBeVisible()
      await expect(page.locator(`main a[href="${next}"]`).first()).toBeVisible()
      expect((await request.get(next)).status()).toBe(200)
      expect((await page.locator('main').innerText()).length).toBeGreaterThan(150)
      expect(await page.evaluate(() => getComputedStyle(document.body).backgroundColor)).toBe('rgb(15, 17, 21)')
      await expectNoHorizontalOverflow(page)
    })
  }

  test('o preço da peça vem com a data, e o do catálogo também', async ({ page, request }) => {
    const component = (await realCatalog(request)).components.find(({ id }) => PART.endsWith(id))
    await page.goto(PART)
    const offer = page.locator('main li').filter({ has: page.getByRole('link', { name: /^Ver na loja/ }) }).first()
    await expect(offer).toContainText(component?.prices[0]?.store ?? 'sem loja')
    await expect(offer).toContainText(/Visto na loja · \d{2}\/\d{2}\/\d{4}/)
    await expect(offer).not.toContainText('recente')
    await page.goto('/catalogo')
    await expect(page.locator('main article').filter({ hasText: component?.short_name ?? '-' }).first()).toContainText(/visto em \d{2}\/\d{2}\/\d{4}/)
  })

  test('o aviso explica o que precisa de JavaScript', async ({ page }) => {
    await page.goto('/')
    // `getByText` do Playwright ignora <noscript>, mesmo quando o navegador o mostra.
    const notice = page.locator('noscript p')
    await expect(notice).toBeVisible()
    await expect(notice).toContainText('ligue o JavaScript')
  })
})

/** Segura as respostas do endereço até `release`, como numa conexão lenta. */
async function hold(page: Page, url: string | RegExp): Promise<() => void> {
  let release = () => {}
  const open = new Promise<void>((resolve) => {
    release = resolve
  })
  await page.route(url, async (route) => {
    await open
    await route.continue()
  })
  return release
}

/** Anota, a cada mudança da página, o h1 e o texto de `selector`. */
async function watch(page: Page, selector: string): Promise<() => Promise<string[]>> {
  await page.addInitScript((target) => {
    const seen: string[] = []
    Object.assign(window, { seen })
    const note = () => {
      if (!document.querySelector('#root > *')) return
      const now = `${document.querySelectorAll('h1').length} ${document.querySelector('h1')?.textContent} | ${document.querySelector(target) ? 'conteúdo' : 'vazio'} | ${document.title}`
      if (now !== seen.at(-1)) seen.push(now)
    }
    document.addEventListener('DOMContentLoaded', () => {
      note()
      new MutationObserver(note).observe(document, { childList: true, subtree: true })
    })
  }, selector)
  return () => page.evaluate(() => (window as unknown as { seen: string[] }).seen)
}

test.describe('passagem para o React', () => {
  for (const [path, selector] of [
    ['/', 'main a[href^="/catalogo?tipo=cpu"]'],
    ['/catalogo', `main article a[href="${PART}"], main article h3 a`],
    [PART, 'main a[rel="sponsored noopener"]'],
    ['/montar/orcamento', 'main a[href="/pc-ate-3000-reais"]'],
    ['/como-funciona', '#desempenho'],
  ] as const) {
    test(`${path}: nada some, o título não muda e a CSP não reclama, nem com a API demorando`, async ({ page }) => {
      const errors = collectPageErrors(page)
      const seen = await watch(page, selector)
      const release = await hold(page, /\/api\/v1\/catalog\/components/)
      await page.goto(path)
      // O rodapé do React consulta o servidor; o do build, não.
      await expect(page.getByText('Servidor: respondendo')).toBeVisible()
      await expect(page.locator(selector).first()).toBeVisible()
      const styles = await page.locator('link[rel="stylesheet"]').count()
      release()
      if (path === PART) await expect(page.getByText('Preço recente')).toBeVisible()
      if (path === '/catalogo') await expect(page.getByRole('button', { name: 'Mostrar mais' })).toBeVisible()
      await page.waitForLoadState('networkidle')
      const states = await seen()
      expect(states).toHaveLength(1)
      expect(states[0]).toMatch(/^1 .+ \| conteúdo \| .+Montaê|^1 .+ \| conteúdo \| Montaê/)
      // O CSS da página já veio no HTML: se o React precisasse de outro, ela teria aparecido sem estilo.
      expect(await page.locator('link[rel="stylesheet"]').count()).toBe(styles)
      expect(await page.locator('#root [inert]').count()).toBe(0)
      expect(errors).toEqual([])
    })
  }

  test('API fora do ar: o erro aparece e a peça do build continua legível, com a data', async ({ page }) => {
    await page.route(/\/api\/v1\/catalog\/components/, (route) => route.abort())
    await page.goto(PART)
    await expect(page.getByRole('alert')).toContainText('Não conseguimos falar com o servidor')
    await expect(page.getByRole('heading', { level: 1, name: 'Ryzen 5 5500' })).toBeVisible()
    await expect(page.locator('main')).toContainText(/Visto na loja · \d{2}\/\d{2}\/\d{4}/)
    await page.getByRole('navigation', { name: 'Navegação principal' }).getByRole('link', { name: 'Como funciona' }).click()
    await expect(page).toHaveTitle('Como funciona · Montaê')
    await expect(page.getByRole('heading', { level: 1, name: 'Como o Montaê funciona' })).toBeVisible()
  })

  test('o que a pessoa digitou, o foco e a rolagem passam para o React', async ({ page }) => {
    await page.setViewportSize({ width: 360, height: 500 })
    const release = await hold(page, /\/assets\/index-.*\.js/)
    await page.goto('/', { waitUntil: 'commit' })
    const field = page.getByLabel('Quanto você pretende gastar?')
    await field.fill('5.000')
    await page.evaluate(() => window.scrollTo({ top: 150, behavior: 'instant' }))
    release()
    await expect(page.getByText('Servidor: respondendo')).toBeAttached()
    await expect(field).toHaveValue('5.000')
    await expect(field).toBeFocused()
    expect(await page.evaluate(() => Math.round(window.scrollY))).toBe(150)
    await field.press('Enter')
    await expect(page).toHaveURL(/\/montar\/orcamento\?orcamento=500000$/)
    await expect(sheet(page)).toBeVisible()
  })

  test('âncora no endereço: para no título, mesmo com a página trocada logo depois', async ({ page }) => {
    const release = await hold(page, /\/assets\/Method-.*\.js/)
    await page.goto('/como-funciona#fonte', { waitUntil: 'commit' })
    const title = page.getByRole('heading', { name: 'Como avaliamos a fonte' })
    // O navegador já rolou até a âncora no HTML do build; o React chega no meio disso.
    await expect(title).toBeInViewport()
    release()
    await expect(page.getByText('Servidor: respondendo')).toBeAttached()
    await expect(title).toBeInViewport()
    expect((await title.boundingBox())?.y).toBeGreaterThan(50)
    expect((await title.boundingBox())?.y).toBeLessThan(150)
  })

  test('quem envia o valor antes de o React carregar recebe a montagem mesmo assim', async ({ page }) => {
    const release = await hold(page, /\/assets\/index-.*\.js/)
    await page.goto('/', { waitUntil: 'commit' })
    await page.getByLabel('Quanto você pretende gastar?').fill('3.000')
    await page.getByLabel('Quanto você pretende gastar?').press('Enter')
    await expect(page).toHaveURL(/\/montar\/orcamento\?valor=3\.000/)
    release()
    await expect(sheet(page)).toBeVisible()
    await expect(page.getByLabel('Quanto você pretende gastar?')).toHaveValue('3.000,00')
  })
})
