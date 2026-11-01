import { expect, test } from '@playwright/test'
import { expectNoHorizontalOverflow } from './helpers.ts'

test.describe('Celular (360 px)', () => {
  test('navega, usa a barra da bancada e não rola para os lados', async ({ page }) => {
    await page.goto('/')
    await expectNoHorizontalOverflow(page)
    await expect(page.getByRole('heading', { level: 1, name: 'Monte seu PC com inteligência.' })).toBeVisible()
    await expect(page.getByRole('button', { name: 'Começar com orçamento' })).toBeVisible()

    await page.getByRole('navigation', { name: 'Navegação principal' }).getByRole('link', { name: 'Catálogo' }).tap()
    await expect(page.getByRole('heading', { level: 1, name: 'Catálogo de componentes' })).toBeVisible()
    await expectNoHorizontalOverflow(page)

    // O nome acessível alterna entre "Abrir" e "Fechar"; o contador identifica o botão nos dois estados.
    const toggle = page.getByRole('button', { name: /Bancada \d\/8/ })
    await expect(toggle).toBeVisible()
    await expect(toggle).toContainText('Bancada 0/8')
    const box = await toggle.boundingBox()
    expect(box?.y ?? 0).toBeGreaterThan(600)

    await page.goto('/catalogo?tipo=psu&preco=com')
    await page.getByRole('button', { name: /^Adicionar à bancada: / }).first().tap()
    await expect(toggle).toContainText('Bancada 1/8')
    await expect(toggle).toContainText('R$')

    await toggle.tap()
    await expect(toggle).toHaveAttribute('aria-expanded', 'true')
    const bench = page.getByRole('complementary', { name: 'Bancada de montagem' })
    await expect(bench.getByText('Subtotal registrado')).toBeVisible()
    await expect(bench.getByText('Compatibilidade não verificada. O motor ainda não avalia montagens manuais.')).toBeVisible()
    await expectNoHorizontalOverflow(page)

    await bench.getByRole('link', { name: 'Escolher processador' }).tap()
    await expect(page).toHaveURL(/\/montar\/pecas\?tipo=cpu/)
    await expect(toggle).toHaveAttribute('aria-expanded', 'false')
    await expect(bench.getByText('Subtotal registrado')).toBeHidden()
  })

  test('filtros recolhidos abrem por botão', async ({ page }) => {
    await page.goto('/catalogo?tipo=motherboard')
    const socket = page.getByLabel('Socket')
    await expect(socket).toBeHidden()
    await page.getByRole('button', { name: /^Filtros/ }).tap()
    await expect(socket).toBeVisible()
    await expectNoHorizontalOverflow(page)
  })

  test('resultados do orçamento cabem na tela e o último item não fica sob a barra', async ({ page }) => {
    await page.goto('/montar/orcamento?orcamento=300000')
    await expect(page.getByRole('heading', { name: /Recomendadas/ })).toBeVisible()
    await expectNoHorizontalOverflow(page)
    await page.getByRole('contentinfo').scrollIntoViewIfNeeded()
    await page.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight))
    const bar = await page.getByRole('button', { name: /Abrir bancada/ }).boundingBox()
    const engineText = await page.getByText(/Motor de recomendação:/).boundingBox()
    expect((engineText?.y ?? 0) + (engineText?.height ?? 0)).toBeLessThanOrEqual(bar?.y ?? 0)
  })

  test('controles têm área de toque confortável', async ({ page }) => {
    await page.goto('/montar/orcamento?orcamento=300000')
    await expect(page.getByRole('heading', { name: /Recomendadas/ })).toBeVisible()
    const small = await page.evaluate(() =>
      [...document.querySelectorAll<HTMLElement>('main button, main input, main select, header a, aside button')]
        .filter((element) => element.offsetParent !== null)
        .map((element) => ({ label: element.getAttribute('aria-label') ?? element.textContent ?? element.tagName, height: element.getBoundingClientRect().height }))
        .filter((item) => item.height < 44),
    )
    expect(small).toEqual([])
  })
})
