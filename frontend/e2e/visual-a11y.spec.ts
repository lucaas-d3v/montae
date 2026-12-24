import AxeBuilder from '@axe-core/playwright'
import type { Page } from '@playwright/test'
import { expect, test } from './fixtures.ts'
import { mkdirSync } from 'node:fs'
import { join } from 'node:path'
import { APP_WITHOUT_CATALOG, collectPageErrors, expectNoHorizontalOverflow, sheet, showAll } from './helpers.ts'

const WIDTHS = [360, 768, 1024, 1440] as const
const OUT = join(import.meta.dirname, 'screenshots')

interface Screen {
  name: string
  url: string
  ready: (page: Page) => Promise<void>
  /** Erro que a tela provoca de propósito; qualquer outro reprova o teste. */
  expectedError?: RegExp
}

const heading = (page: Page, name: RegExp | string) => expect(page.getByRole('heading', { name }).first()).toBeVisible()

const SCREENS: Screen[] = [
  { name: 'home', url: '/', ready: async (page) => { await expect(page.getByRole('link', { name: /Processadores/ })).toBeVisible() } },
  { name: 'orcamento-vazio', url: '/montar/orcamento', ready: (page) => heading(page, 'Seu PC pelo valor que você tem') },
  { name: 'orcamento-5000', url: '/montar/orcamento?orcamento=500000', ready: async (page) => { await expect(sheet(page).getByRole('link', { name: /visto na / }).first()).toBeVisible() } },
  { name: 'orcamento-700-sem-recomendacao', url: '/montar/orcamento?orcamento=70000', ready: (page) => heading(page, 'Com R$ 700 ainda não dá') },
  { name: 'guia-2000', url: '/pc-ate-2000-reais', ready: (page) => heading(page, /^PC até R\$ 2\.000/) },
  { name: 'guia-3000', url: '/pc-ate-3000-reais', ready: (page) => heading(page, /^PC até R\$ 3\.000/) },
  { name: 'guia-placa-mae', url: '/placa-mae-para-ryzen-3-3200g', ready: (page) => heading(page, 'Que placa-mãe serve no Ryzen 3 3200G?') },
  { name: 'guia-montagem', url: '/como-montar-pc', ready: (page) => heading(page, 'Como montar um PC, passo a passo') },
  { name: 'comparacao', url: '/comparar-ryzen-5-5500-e-core-i3-12100', ready: (page) => heading(page, 'Ryzen 5 5500 ou Core i3-12100: qual comprar?') },
  { name: 'fps', url: '/fps-por-placa-de-video', ready: (page) => heading(page, 'Quantos FPS cada placa de vídeo faz') },
  { name: 'acessorios', url: '/acessorios-para-pc', ready: (page) => heading(page, 'O que comprar além das peças do PC') },
  { name: 'pronto-ou-montar', url: '/pc-pronto-ou-montar', ready: (page) => heading(page, 'PC pronto ou montar: qual sai mais barato?') },
  { name: 'guia-4000', url: '/pc-ate-4000-reais', ready: (page) => heading(page, /^PC até R\$ 4\.000/) },
  { name: 'guias', url: '/guias', ready: (page) => heading(page, 'Guias para montar seu PC') },
  { name: 'lista', url: '/montar/lista?orcamento=200000&pecas=cpu-amd-ryzen-3-3200g,mb-pcyes-b450-pcyb450-rz564,ram-kingston-kvr32n22s8-8,case-keytime-edge,psu-gamemax-gs600,ssd-wd-green-wds240g3g0a', ready: (page) => heading(page, 'Lista de compras') },
  { name: 'pecas', url: '/montar/pecas?tipo=motherboard', ready: (page) => heading(page, 'Montar por peças') },
  { name: 'catalogo', url: '/catalogo?tipo=cpu', ready: async (page) => { await expect(page.getByRole('article').first()).toBeVisible() } },
  { name: 'catalogo-sem-resultado', url: '/catalogo?q=nao-existe-xyz', ready: (page) => heading(page, 'Nenhum componente com esses filtros') },
  { name: 'detalhe', url: '/catalogo/cpu-intel-xeon-e5-2650-v4', ready: (page) => heading(page, 'Onde comprar') },
  { name: 'detalhe-conflito', url: '/catalogo/mb-machinist-pr9-x99', ready: (page) => heading(page, 'Onde comprar') },
  { name: 'como-funciona', url: '/como-funciona', ready: (page) => heading(page, 'O que ainda não fazemos') },
  { name: 'contato', url: '/contato', ready: (page) => heading(page, 'Contato') },
  { name: 'privacidade', url: '/privacidade', ready: (page) => heading(page, 'Privacidade') },
  { name: 'afiliados', url: '/afiliados', ready: (page) => heading(page, 'Aviso de afiliados') },
  // Pelo Nginx, o próprio endereço responde 404, e o navegador registra isso no console.
  { name: 'nao-encontrada', url: '/nao-existe', ready: (page) => heading(page, 'Esta página não existe'), expectedError: /^console: Failed to load resource: .*404/ },
  // Sem catálogo, /health responde 503 de propósito, e o navegador registra isso no console.
  { name: 'catalogo-indisponivel', url: `${APP_WITHOUT_CATALOG}/catalogo`, ready: (page) => heading(page, 'Catálogo indisponível'), expectedError: /^console: Failed to load resource: .*503/ },
]

async function checkAxe(page: Page): Promise<void> {
  // Sempre na mesma posição: no meio da rolagem, o cabeçalho fixo cobre parte de um link e o target-size passa a
  // depender de onde o clique anterior deixou a página.
  await page.evaluate(() => window.scrollTo(0, 0))
  const results = await new AxeBuilder({ page }).withTags(['wcag2a', 'wcag2aa', 'wcag21a', 'wcag21aa', 'wcag22aa']).analyze()
  const summary = results.violations.map((violation) => `${violation.id} (${violation.impact}): ${violation.nodes.map((node) => node.target.join(' ')).slice(0, 3).join(' | ')}`)
  expect(summary).toEqual([])
}

for (const width of WIDTHS) {
  test.describe(`${width} px`, () => {
    test.use({ viewport: { width, height: width < 768 ? 740 : 900 } })

    for (const screen of SCREENS) {
      test(`${screen.name}: sem rolagem lateral, sem violação de acessibilidade, sem erro`, async ({ page }) => {
        const errors = collectPageErrors(page)
        await page.goto(screen.url)
        await screen.ready(page)
        await expectNoHorizontalOverflow(page)
        await checkAxe(page)
        mkdirSync(join(OUT, String(width)), { recursive: true })
        await page.screenshot({ path: join(OUT, String(width), `${screen.name}.png`), fullPage: false })
        // Só requisições esperadas falham (404 do catálogo inexistente não existe; rede não deve falhar).
        expect(errors.filter((error) => !screen.expectedError?.test(error))).toEqual([])
      })
    }

    test('por que esta configuração, expandido', async ({ page }) => {
      await page.goto('/montar/orcamento?orcamento=500000')
      await page.getByRole('button', { name: 'Por que essas peças?' }).first().click()
      await expect(page.getByText('Verificações de compatibilidade').first()).toBeVisible()
      await expectNoHorizontalOverflow(page)
      await checkAxe(page)
      mkdirSync(join(OUT, String(width)), { recursive: true })
      await page.screenshot({ path: join(OUT, String(width), 'por-que-esta-configuracao.png') })
    })

    test('comparação e bancada preenchida', async ({ page }) => {
      await page.goto('/montar/orcamento?orcamento=500000')
      await showAll(page)
      await page.getByRole('button', { name: 'Levar para a bancada: Opção 1', exact: true }).click()
      await page.getByRole('button', { name: 'Comparar: Opção 1', exact: true }).click()
      await page.getByRole('button', { name: 'Comparar: Opção 2', exact: true }).click()
      const compare = page.getByRole('region', { name: 'Comparação de configurações' })
      await expect(compare).toBeVisible()
      await expectNoHorizontalOverflow(page)
      await checkAxe(page)
      mkdirSync(join(OUT, String(width)), { recursive: true })
      await compare.screenshot({ path: join(OUT, String(width), 'comparacao.png') })
      if (width < 1024) await page.getByRole('button', { name: /Abrir bancada/ }).click()
      const bench = page.getByRole('complementary', { name: 'Bancada de montagem' })
      await expect(bench.getByText('Soma das peças')).toBeVisible()
      await expectNoHorizontalOverflow(page)
      await checkAxe(page)
      await page.screenshot({ path: join(OUT, String(width), 'bancada-preenchida.png') })
    })
  })
}
