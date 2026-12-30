import { test } from './fixtures.ts'
import { sheet } from './helpers.ts'

// Só para gerar prints da UI nova (branch ui/prints). Não entra no PR.
const SIZES = { celular: { width: 360, height: 780 }, desktop: { width: 1440, height: 900 } } as const
const OUT = 'test-results/prints'

for (const [size, viewport] of Object.entries(SIZES)) {
  test.describe(size, () => {
    test.use({ viewport })

    test(`${size}: home`, async ({ page }) => {
      await page.goto('/')
      await page.getByRole('article').first().waitFor()
      await page.screenshot({ path: `${OUT}/${size}-1-home.png`, fullPage: true })
    })

    test(`${size}: orçamento de R$ 1.500 com kit de risco`, async ({ page }) => {
      await page.goto('/montar/orcamento?orcamento=150000')
      await sheet(page).waitFor()
      await page.screenshot({ path: `${OUT}/${size}-2-orcamento-1500-topo.png` })
      await page.screenshot({ path: `${OUT}/${size}-3-orcamento-1500-inteiro.png`, fullPage: true })
    })

    test(`${size}: orçamento de R$ 3.000 com abas e Antes de pagar aberto`, async ({ page }) => {
      await page.goto('/montar/orcamento?orcamento=300000&modo=seguro')
      await sheet(page).waitFor()
      await page.getByRole('tablist').first().scrollIntoViewIfNeeded()
      await page.screenshot({ path: `${OUT}/${size}-4-orcamento-3000-abas.png` })
      await sheet(page).getByRole('button', { name: /Antes de pagar/ }).click()
      await sheet(page).getByRole('link', { name: /Mandar no WhatsApp/ }).scrollIntoViewIfNeeded()
      await page.screenshot({ path: `${OUT}/${size}-5-orcamento-3000-acoes.png` })
      await page.screenshot({ path: `${OUT}/${size}-6-orcamento-3000-inteiro.png`, fullPage: true })
    })
  })
}
