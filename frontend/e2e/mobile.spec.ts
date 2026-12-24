import { expect, test } from './fixtures.ts'
import { brl, expectNoHorizontalOverflow, realCatalog, realRecommend, sheet, showAll } from './helpers.ts'

test.describe('Celular (360 px)', () => {
  test('navega, usa a barra da bancada e não rola para os lados', async ({ page }) => {
    await page.goto('/')
    await expectNoHorizontalOverflow(page)
    await expect(page.getByRole('heading', { level: 1, name: 'O melhor PC que cabe no seu bolso' })).toBeVisible()
    await expect(page.getByRole('button', { name: 'Montar meu PC' })).toBeVisible()

    await page.getByRole('navigation', { name: 'Navegação principal' }).getByRole('link', { name: 'Catálogo' }).tap()
    await expect(page.getByRole('heading', { level: 1, name: 'Peças e preços' })).toBeVisible()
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
    await expect(bench.getByText('Soma das peças')).toBeVisible()
    await expect(bench.getByText('Ainda não há peças para comparar')).toBeVisible()
    await expectNoHorizontalOverflow(page)

    await bench.getByRole('link', { name: 'Escolher processador' }).tap()
    await expect(page).toHaveURL(/\/montar\/pecas\?tipo=cpu/)
    await expect(toggle).toHaveAttribute('aria-expanded', 'false')
    await expect(bench.getByText('Soma das peças')).toBeHidden()
  })

  test('marcar SSD, gabinete e fonte como já tenho derruba o total exatamente o preço deles', async ({ page, request }) => {
    const paid = await realRecommend(request, 500_000, 10, { mustUseExisting: ['cpu-amd-ryzen-3-3200g'] })
    const first = paid.configs[0]
    if (!first?.total_price_cents) throw new Error('o catálogo de referência precisa de uma recomendação paga')
    const ids = first.id.split('|')
    const { components } = await realCatalog(request)
    const byId = new Map(components.map((component) => [component.id, component]))
    const ownedIds = ids.filter((id) => ['storage', 'case', 'psu'].includes(byId.get(id)?.component_type ?? ''))
    const mustIds = ids.filter((id) => !ownedIds.includes(id))
    expect(ownedIds).toHaveLength(3)
    const ownedSum = ownedIds.reduce((sum, id) => sum + (byId.get(id)?.price_cents ?? 0), 0)

    const mine = await realRecommend(request, 500_000, 10, { mustUseExisting: mustIds, ownedComponentIds: ownedIds })
    expect(mine.configs[0]?.id).toBe(first.id)
    expect(first.total_price_cents - (mine.configs[0]?.total_price_cents ?? 0)).toBe(ownedSum)
    const expectedTotal = mine.configs[0]?.total_price_cents ?? 0

    await page.goto('/montar/orcamento?orcamento=500000&pecas=cpu-amd-ryzen-3-3200g')
    await expect(sheet(page)).toBeVisible()
    await showAll(page)
    await page.getByRole('button', { name: 'Levar para a bancada: Opção 1', exact: true }).tap()
    const bench = page.getByRole('complementary', { name: 'Bancada de montagem' })
    const toggle = page.getByRole('button', { name: new RegExp(`Bancada ${ids.length}/${ids.length}`) })
    await expect(toggle).toContainText(`Bancada ${ids.length}/${ids.length}`)
    await toggle.tap()
    await expect(toggle).toHaveAttribute('aria-expanded', 'true')
    await bench.getByRole('button', { name: 'Vou comprar: marcar armazenamento como já tenho' }).tap()
    await bench.getByRole('button', { name: 'Vou comprar: marcar gabinete como já tenho' }).tap()
    await bench.getByRole('button', { name: 'Vou comprar: marcar fonte como já tenho' }).tap()
    await expect(bench.getByText('Falta comprar')).toBeVisible()
    await expect(bench).toContainText(brl(expectedTotal))
    await expectNoHorizontalOverflow(page)
    await bench.getByRole('link', { name: 'Ver a lista de compras' }).tap()

    await expect(page).toHaveURL(/\/montar\/lista\?/)
    const resultUrl = new URL(page.url())
    expect(resultUrl.searchParams.get('pecas')).toBe(mustIds.join(','))
    expect(resultUrl.searchParams.get('ja_tenho')).toBe(ownedIds.join(','))
    const list = page.getByRole('article', { name: 'Lista de compras' })
    await expect(list.getByText('Falta comprar')).toBeVisible()
    await expect(list).toContainText(brl(expectedTotal))
    await expect(list.getByText('Você já tem')).toHaveCount(3)
    await expect(list.getByRole('link', { name: /visto na / })).toHaveCount(ids.length - 3)
    await list.getByRole('button', { name: 'Trocar processador' }).tap()
    await expectNoHorizontalOverflow(page)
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
    const barToggle = page.getByRole('button', { name: /Abrir bancada/ })
    await page.goto('/montar/orcamento?orcamento=500000')
    await expect(sheet(page)).toBeVisible()
    await expectNoHorizontalOverflow(page)
    // Vazia, a barra só cobriria os botões de compra.
    await expect(barToggle).toBeHidden()
    await page.goto('/catalogo/cpu-amd-ryzen-5-5500')
    await expect(page.getByRole('link', { name: /Procurar na Amazon/ })).toBeVisible()
    await expect(barToggle).toBeHidden()
    // Ela aparece assim que a primeira peça entra.
    await page.getByRole('button', { name: /^Adicionar à bancada/ }).first().tap()
    await expect(barToggle).toBeVisible()

    await page.goto('/catalogo?tipo=psu&preco=com')
    await page.getByRole('button', { name: /^Adicionar à bancada: / }).first().tap()
    await page.goto('/montar/orcamento?orcamento=500000')
    await expect(sheet(page)).toBeVisible()
    await page.getByRole('contentinfo').scrollIntoViewIfNeeded()
    await page.evaluate(() => window.scrollTo(0, document.documentElement.scrollHeight))
    const bar = await barToggle.boundingBox()
    const engineText = await page.getByText(/Servidor:/).boundingBox()
    expect((engineText?.y ?? 0) + (engineText?.height ?? 0)).toBeLessThanOrEqual(bar?.y ?? 0)
  })

  test('controles têm área de toque confortável', async ({ page }) => {
    await page.goto('/montar/orcamento?orcamento=500000')
    await expect(sheet(page)).toBeVisible()
    const small = await page.evaluate(() =>
      [...document.querySelectorAll<HTMLElement>('main button, main input, main select, header a, aside button')]
        .filter((element) => element.offsetParent !== null)
        .map((element) => ({
          label: element.getAttribute('aria-label') ?? element.textContent ?? element.tagName,
          // O toque numa caixa de seleção vale no rótulo inteiro.
          height: (element.closest('label') ?? element).getBoundingClientRect().height,
        }))
        .filter((item) => item.height < 44),
    )
    expect(small).toEqual([])
  })
})
