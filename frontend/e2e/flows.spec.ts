import guides from '../test-data/guides.json' with { type: 'json' }
import { expect, test } from './fixtures.ts'
import { brl, collectPageErrors, count, expectNoHorizontalOverflow, realCatalog, realRecommend, sheet, showAll } from './helpers.ts'

// Com este processador, o PC mais barato é todo de peças avulsas e confirmadas.
const LOOSE = { mustUseExisting: ['cpu-amd-ryzen-3-3200g'] }
const LOOSE_URL = '/montar/orcamento?orcamento=500000&pecas=cpu-amd-ryzen-3-3200g'

test.describe('Montagem por orçamento', () => {
  test('da home ao resultado de R$ 5.000, com os dados reais do motor', async ({ page, request }) => {
    const errors = collectPageErrors(page)
    const real = await realRecommend(request, 500_000)

    await page.goto('/')
    await expect(page.getByRole('heading', { level: 1, name: 'O melhor PC que cabe no seu bolso' })).toBeVisible()
    await page.getByLabel('Quanto você pretende gastar?').fill('5.000')
    await page.getByRole('button', { name: 'Montar meu PC' }).click()

    await expect(page).toHaveURL(/\/montar\/orcamento\?orcamento=500000$/)
    const best = real.picks[real.picks.length - 1]
    await expect(sheet(page).getByRole('heading', { name: 'O melhor PC até R$ 5.000' })).toBeVisible()
    await expect(sheet(page).getByRole('link', { name: best?.config.cpu.short_name, exact: true })).toBeVisible()
    // Um kit é uma compra só.
    const bestKit = best?.config.kit
    await expect(sheet(page).getByRole('link', { name: /visto na / })).toHaveCount(bestKit ? 9 - bestKit.component_ids.length : 8)
    await page.getByRole('tab', { name: /Mais em conta/ }).click()
    await expect(page).toHaveURL(/opcao=cheapest/)
    await expect(sheet(page).getByRole('heading', { name: 'O PC mais em conta' })).toBeVisible()

    await showAll(page)
    const recommended = page.getByRole('region', { name: /Cabem no orçamento/ })
    // Sem contagem gigante no título (consenso C47).
    await expect(recommended.getByRole('heading', { name: /Cabem no orçamento/ })).not.toContainText(count(real.configs_pagination.total))
    const review = page.getByRole('region', { name: /Com ressalva/ })
    await expect(review.getByRole('heading', { name: /Com ressalva/ })).toBeVisible()

    if (real.configs_pagination.total > 0) {
      const first = real.configs[0]
      await expect(recommended.getByRole('article')).toHaveCount(real.configs.length)
      const card = recommended.getByRole('article', { name: 'Opção 1', exact: true })
      await expect(card.getByRole('link', { name: first?.cpu.short_name })).toBeVisible()
      await expect(card.getByText(first?.compatibility === 'confirmed' ? 'Compatibilidade confirmada' : 'Sai barato porque tem risco')).toBeVisible()
      await expect(card.getByText('Fonte adequada pela estimativa')).toBeVisible()
      await expect(card.getByText('Dentro do orçamento')).toBeVisible()
      await expect(page.getByText('Fonte confirmada')).toHaveCount(0)

      await card.getByRole('button', { name: 'Por que essas peças?' }).click()
      await expect(card.getByText(`${first?.compatibility_checks[0]?.code}: ${first?.compatibility_checks[0]?.reason}`)).toBeVisible()
      await expect(card.getByText(`${first?.psu_assessment.required_watts} W exigidos de ${first?.psu_assessment.psu_watts} W nominais`)).toBeVisible()
      await expect(card.getByText(first?.psu_assessment.method ?? '', { exact: true })).toBeVisible()
      await expect(page).toHaveURL(/config=/)

      await page.reload()
      await expect(recommended.getByRole('article', { name: 'Opção 1', exact: true }).getByText('Verificações de compatibilidade')).toBeVisible()
    }

    await review.getByRole('button', { name: /com ressalva/ }).click({ trial: real.configs_pagination.total === 0 })
    await expect(review.getByRole('article').first()).toBeVisible()
    await expect(review.getByText(real.review_candidates[0]?.review_reasons[0]?.message ?? '').first()).toBeVisible()
    expect(errors).toEqual([])
  })

  test('com dinheiro de sobra, o PC mais barato fica em uma linha com o risco, e o link mostra tudo', async ({ page, request }) => {
    const real = await realRecommend(request, 1_000_000)
    const cheapest = real.cheapest_within_budget
    if (!cheapest?.kit || !cheapest.total_price_cents) throw new Error('o catálogo de referência mudou: o teste precisa de um kit no PC mais barato')
    expect(real.picks.map((pick) => pick.config.id)).not.toContain(cheapest.id)
    await page.goto('/montar/orcamento?orcamento=1000000')
    const link = page.getByRole('link', { name: 'Ver o PC mais barato' })
    const line = page.getByRole('paragraph').filter({ has: link })
    await expect(line).toContainText(/Tem risco: .+ Sai por/)
    await expect(line).toContainText(brl(cheapest.total_price_cents))
    await link.click()
    const list = page.getByRole('article', { name: 'Lista de compras' })
    for (const text of cheapest.kit.risks) await expect(list).toContainText(text)
    await expect(list.locator('p > strong')).toContainText(brl(cheapest.total_price_cents))
  })

  test('valor baixo demais: diz quanto falta e mostra o PC mais barato', async ({ page, request }) => {
    const real = await realRecommend(request, 70_000)
    const minimum = real.cheapest_available?.total_price_cents ?? 0
    expect(minimum).toBeGreaterThan(70_000)
    await page.goto('/montar/orcamento?orcamento=70000')
    await expect(page.getByRole('heading', { name: 'Com R$ 700 ainda não dá' })).toBeVisible()
    await expect(sheet(page)).toContainText((minimum / 100).toLocaleString('pt-BR', { minimumFractionDigits: 2 }))
    await showAll(page)
    await expect(page.getByRole('region', { name: /Com ressalva/ }).getByRole('article').first()).toBeVisible()
  })

  test('valor inválido fica no navegador e o foco vai para o campo', async ({ page }) => {
    let called = false
    page.on('request', (request) => {
      if (request.url().includes('/mount/recommend')) called = true
    })
    await page.goto('/montar/orcamento')
    const input = page.getByLabel('Quanto você pretende gastar?')
    await input.fill('muito dinheiro')
    await page.getByRole('button', { name: 'Montar meu PC' }).click()
    await expect(page.getByRole('alert')).toContainText('Informe um valor em reais')
    await expect(input).toBeFocused()
    expect(called).toBe(false)
  })

  test('compara duas configurações no navegador, sem chamar /mount/compare', async ({ page, request }) => {
    const real = await realRecommend(request, 500_000)
    expect(real.configs.length, 'o catálogo de referência precisa de 3 recomendações').toBeGreaterThanOrEqual(3)
    let compareCalled = false
    page.on('request', (r) => {
      if (r.url().includes('/mount/compare')) compareCalled = true
    })
    await page.goto('/montar/orcamento?orcamento=500000')
    await showAll(page)
    await page.getByRole('button', { name: 'Comparar: Opção 1', exact: true }).click()
    await page.getByRole('button', { name: 'Comparar: Opção 2', exact: true }).click()
    const compare = page.getByRole('region', { name: 'Comparação de configurações' })
    await expect(compare.getByText('Duas configurações lado a lado')).toBeVisible()
    await expect(compare.getByText('OPÇÃO 01')).toBeVisible()
    await expect(compare.getByText('OPÇÃO 02')).toBeVisible()
    await expect(page.getByRole('button', { name: 'Comparar: Opção 3', exact: true })).toBeDisabled()
    await compare.getByRole('button', { name: 'Tirar da comparação: Opção 1' }).click()
    await expect(page.getByRole('button', { name: 'Comparar: Opção 3', exact: true })).toBeEnabled()
    expect(compareCalled).toBe(false)
  })

  test('a paginação é independente e fica na URL', async ({ page, request }) => {
    const real = await realRecommend(request, 500_000)
    expect(real.configs_pagination.total, 'o catálogo de referência precisa de mais de uma página').toBeGreaterThan(10)
    await page.goto('/montar/orcamento?orcamento=500000')
    await showAll(page)
    const recommended = page.getByRole('region', { name: /Cabem no orçamento/ })
    await recommended.getByRole('button', { name: 'Próxima' }).click()
    await expect(page).toHaveURL(/config_page=2/)
    await expect(recommended.getByRole('article', { name: 'Opção 11', exact: true })).toBeVisible()
    await expect(recommended.getByText('Página 2 de')).toBeVisible()
    await page.reload()
    await expect(recommended.getByRole('article', { name: 'Opção 11', exact: true })).toBeVisible()
    await page.goBack()
  })

  test('voltar pelo menu reabre a última consulta', async ({ page }) => {
    await page.goto('/montar/orcamento?orcamento=500000')
    await expect(sheet(page)).toBeVisible()
    const nav = page.getByRole('navigation', { name: 'Navegação principal' })
    await nav.getByRole('link', { name: 'Catálogo' }).click()
    await expect(page.getByRole('heading', { level: 1, name: 'Peças e preços' })).toBeVisible()
    await nav.getByRole('link', { name: 'Orçamento' }).click()
    await expect(page).toHaveURL(/orcamento=500000/)
    await expect(sheet(page)).toBeVisible()
  })

  test('troca uma peça na folha e a lista nova tem link próprio, volta e vai para a bancada', async ({ page }) => {
    await page.goto('/montar/orcamento?orcamento=300000')
    const swap = sheet(page).getByRole('button', { name: 'Trocar armazenamento' })
    await swap.click()
    await sheet(page).getByRole('button', { name: /^SSD WD Green 480 GB.*a mais/ }).click()
    await expect(page).toHaveURL(/\/montar\/lista\?orcamento=300000&pecas=/)
    const list = page.getByRole('article', { name: 'Lista de compras' })
    await expect(list.getByRole('link', { name: 'SSD WD Green 480 GB', exact: true })).toBeVisible()
    await expect(list.getByText(/(a mais do que os|Sobram .+ dos) seus R\$\s3\.000/)).toBeVisible()
    // Uma segunda troca fica na mesma página, com o foco na linha que mudou.
    const before = page.url()
    await list.getByRole('button', { name: 'Trocar fonte' }).click()
    await list.getByRole('listitem').filter({ hasText: 'Fonte' }).getByRole('button', { name: /a mais|a menos/ }).first().click()
    await expect(list.getByRole('button', { name: 'Trocar fonte' })).toBeFocused()
    await expect(list.getByRole('status')).toContainText('Fonte:')
    // O link sozinho refaz a lista. A mensagem da troca pode sair antes de o endereço mudar.
    await expect(page).not.toHaveURL(before)
    const url = page.url()
    await expect(page.locator('[aria-busy="true"]')).toHaveCount(0)
    const total = await list.locator('p > strong').innerText()
    await page.goto('/')
    await page.goto(url)
    await expect(list.locator('p > strong')).toHaveText(total)
    await list.getByRole('button', { name: 'Editar na bancada' }).click()
    await expect(page).toHaveURL(/\/montar\/pecas$/)
    await expect(page.getByText('8/8 peças')).toBeVisible()
  })

  test('no PIX, o total, as lojas e a troca usam o preço à vista', async ({ page, request }) => {
    await page.goto('/montar/orcamento?orcamento=300000&opcao=cheapest')
    const card = await sheet(page).locator('p > strong').innerText()
    await page.getByRole('checkbox', { name: /^Vou pagar no PIX/ }).check()
    await expect(page).toHaveURL(/pagar=pix/)
    await page.getByRole('tab', { name: /Mais em conta/ }).click()
    await expect(sheet(page).getByText('Total no PIX')).toBeVisible()
    const { components } = await realCatalog(request)
    const response = await request.post('/api/v1/mount/recommend', { data: { budget_cents: 300_000, pay_with_pix: true } })
    const config = (await response.json()).picks[0].config
    await expect(sheet(page).locator('p > strong')).toContainText(brl(config.total_price_cents))
    expect(card).not.toContain(brl(config.total_price_cents))
    // A soma das linhas é o total, e a loja é a da oferta escolhida.
    const psu = components.find((component) => component.id === config.psu.id)!
    const offer = psu.prices.find((price) => price.id === psu.pix_price_id)!
    const row = sheet(page).getByRole('listitem').filter({ hasText: 'Fonte' })
    await expect(row).toContainText(brl(offer.pix_price_cents ?? offer.price_cents))
    await expect(row.getByRole('link', { name: `visto na ${offer.store}` })).toHaveAttribute('href', `/r/${offer.id}`)
    // A troca leva a escolha de pagamento junto.
    await sheet(page).getByRole('button', { name: 'Trocar armazenamento' }).click()
    await sheet(page).getByRole('button', { name: /a mais/ }).first().click()
    await expect(page).toHaveURL(/\/montar\/lista\?.*pagar=pix/)
    await expect(page.getByRole('article', { name: 'Lista de compras' }).getByText('Total no PIX')).toBeVisible()
  })

  test('no modo seguro, só entra a própria loja ou loja oficial, e a lista guarda a escolha', async ({ page, request }) => {
    await page.goto('/montar/orcamento?orcamento=300000&opcao=cheapest')
    await expect(sheet(page).getByText(/por (um parceiro|parceiros) dentro da loja/)).toBeVisible()
    await page.getByRole('radio', { name: /^Seguro/ }).check()
    await expect(page).toHaveURL(/modo=seguro/)
    await page.getByRole('tab', { name: /Mais em conta/ }).click()
    await expect(sheet(page).getByText(/^Todas as peças são vendidas (pela própria loja|por lojas oficiais)/)).toBeVisible()

    const response = await request.post('/api/v1/mount/recommend', { data: { budget_cents: 300_000, store_sold_only: true } })
    const { picks } = (await response.json()) as { picks: { config: { total_price_cents: number } }[] }
    await expect(sheet(page).locator('p > strong')).toContainText(brl(picks[0]?.config.total_price_cents ?? 0))
    const { components } = await realCatalog(request)
    const offers = new Map(components.flatMap((component) => component.prices.map((price) => [price.id, price])))
    for (const link of await sheet(page).getByRole('link', { name: /visto na / }).all()) {
      expect(offers.get((await link.getAttribute('href'))?.replace('/r/', '') ?? '')?.sold_by).toMatch(/^(store|official)$/)
    }
    // A troca e a lista de compras continuam no modo seguro.
    await sheet(page).getByRole('button', { name: 'Trocar gabinete' }).click()
    await sheet(page).getByRole('button', { name: /a mais/ }).first().click()
    await expect(page).toHaveURL(/\/montar\/lista\?.*modo=seguro/)
    await expect(page.getByText(/^Todas as peças são vendidas (pela própria loja|por lojas oficiais)/)).toBeVisible()
  })

  test('para estudo e trabalho, o melhor PC não gasta com placa de vídeo, e o endereço guarda a escolha', async ({ page, request }) => {
    await page.goto('/montar/orcamento?orcamento=300000&opcao=best')
    await expect(sheet(page).getByText('Placa de vídeo', { exact: true })).toBeVisible()
    await page.getByRole('radio', { name: /^Estudo e trabalho/ }).check()
    await expect(page).toHaveURL(/uso=trabalho/)
    await page.getByRole('tab', { name: /^Melhor/ }).click()

    const response = await request.post('/api/v1/mount/recommend', { data: { budget_cents: 300_000, usage: 'work' } })
    const { picks } = (await response.json()) as { picks: { config: { total_price_cents: number; gpu: unknown } }[] }
    const best = picks[picks.length - 1]?.config
    expect(best?.gpu).toBeNull()
    await expect(sheet(page).locator('p > strong')).toContainText(brl(best?.total_price_cents ?? 0))
    await expect(sheet(page).getByText('Placa de vídeo', { exact: true })).toHaveCount(0)

    await page.reload()
    await expect(page.getByRole('radio', { name: /^Estudo e trabalho/ })).toBeChecked()
  })

  test('o topo, a bancada e a avaliação voltam para a consulta com as mesmas escolhas', async ({ page }) => {
    const choices = 'modo=seguro&uso=trabalho'
    await page.goto(`/montar/orcamento?orcamento=400000&${choices}&opcao=best`)
    const total = await sheet(page).locator('p > strong').innerText()
    await sheet(page).getByRole('button', { name: 'Editar na bancada' }).click()
    await expect(page).toHaveURL(/\/montar\/pecas/)
    await expect(page.getByRole('link', { name: 'Ver a avaliação' })).toHaveAttribute('href', new RegExp(choices))
    await expect(page.getByRole('link', { name: 'Ver a lista de compras' })).toHaveAttribute('href', new RegExp(choices))

    await page.getByRole('navigation', { name: 'Navegação principal' }).getByRole('link', { name: 'Orçamento' }).click()
    await expect(page).toHaveURL(new RegExp(`orcamento=400000&${choices}$`))
    await expect(page.getByRole('radio', { name: /^Seguro/ })).toBeChecked()
    await expect(page.getByRole('radio', { name: /^Estudo e trabalho/ })).toBeChecked()
    await page.getByRole('tab', { name: /^Melhor/ }).click()
    await expect(sheet(page).locator('p > strong')).toHaveText(total)
  })

  test('o kit com risco só aparece no Econômico, com o risco antes do total, e segue até a bancada', async ({ page, request }) => {
    const real = await realRecommend(request, 300_000)
    const best = real.picks[real.picks.length - 1]?.config
    const kit = best?.kit
    if (!best?.total_price_cents || !kit) throw new Error('o catálogo de referência mudou: o teste precisa de um kit no melhor PC de R$ 3.000')
    await page.goto('/montar/orcamento?orcamento=300000&opcao=best')
    const risk = sheet(page).locator('section').filter({ has: page.getByRole('heading', { name: /^Tem risco/ }) })
    for (const text of kit.risks) await expect(risk).toContainText(text)
    await expect(sheet(page).getByText('Vem no kit')).toHaveCount(kit.component_ids.length - 1)
    await expect(sheet(page).getByText(/confirmam que elas funcionam juntas/)).toHaveCount(0)
    const [riskBox, totalBox] = await Promise.all([risk.boundingBox(), sheet(page).locator('p > strong').boundingBox()])
    expect((riskBox?.y ?? 0) + (riskBox?.height ?? 0)).toBeLessThanOrEqual(totalBox?.y ?? 0)

    await risk.getByRole('link', { name: 'Ver esse PC' }).click()
    const safer = page.getByRole('article', { name: 'Lista de compras' })
    await expect(safer).toContainText('confirmam que elas funcionam juntas')
    await expect(safer.getByRole('heading', { name: /^Tem risco/ })).toHaveCount(0)
    await page.goBack()

    await sheet(page).getByRole('button', { name: 'Editar na bancada' }).click()
    await expect(page.getByRole('complementary', { name: 'Bancada de montagem' })).toContainText(brl(best.total_price_cents))

    await page.goto('/montar/orcamento?orcamento=300000&modo=seguro')
    await expect(sheet(page)).toBeVisible()
    await expect(page.getByRole('heading', { name: /^Tem risco/ })).toHaveCount(0)
  })

  test('o exemplo da home não traz kit de risco, e o link abre o mesmo PC', async ({ page }) => {
    await page.goto('/')
    const sample = page.getByRole('article', { name: 'O melhor PC até R$ 3.000' })
    const total = await sample.locator('p > strong').innerText()
    await expect(page.getByRole('heading', { name: /^Tem risco/ })).toHaveCount(0)
    await page.getByRole('link', { name: 'Abrir este PC com os links das lojas' }).click()
    await expect(page).toHaveURL(/modo=seguro/)
    await expect(sheet(page).getByRole('link', { name: /visto na / }).first()).toBeVisible()
    await expect(sheet(page).locator('p > strong')).toHaveText(total)
  })

  test('se um kit de risco chegar ao exemplo da home, o risco vem antes do total', async ({ page, request }) => {
    const real = await realRecommend(request, 300_000)
    const risks = real.picks[real.picks.length - 1]?.config.kit?.risks ?? []
    if (risks.length === 0) throw new Error('o catálogo de referência mudou: o teste precisa de um kit de risco no melhor PC de R$ 3.000')
    await page.route('**/api/v1/mount/recommend**', (route) => route.fulfill({ json: real }))
    await page.setViewportSize({ width: 360, height: 780 })
    await page.goto('/')
    const sample = page.getByRole('article', { name: 'O melhor PC até R$ 3.000' })
    const totalBox = await sample.locator('p > strong').boundingBox()
    for (const text of risks) {
      const box = await sample.getByText(text).boundingBox()
      expect((box?.y ?? Infinity) + (box?.height ?? 0)).toBeLessThanOrEqual(totalBox?.y ?? 0)
    }
    await expectNoHorizontalOverflow(page)
  })

  test('com dois pentes iguais, a lista manda comprar as 2 unidades no mesmo anúncio', async ({ page }) => {
    const parts = ['cpu-amd-ryzen-3-3200g', 'mb-msi-a520m-a-pro', 'ram-lexar-ld4au008g-b3200gsst-x2', 'ssd-spectrum-warp-240g', 'cooler-brazilpc-cl-823', 'case-squad-vault-sgno100', 'psu-squad-anchor-sfn400']
    await page.goto(`/montar/lista?orcamento=300000&pecas=${parts.join(',')}`)
    const list = page.getByRole('article', { name: 'Lista de compras' })
    await expect(list.getByText('2x Lexar 8 GB DDR4 3200').first()).toBeVisible()
    await expect(list.getByText(/ponha 2 unidades no carrinho, do mesmo anúncio/)).toBeVisible()
    const href = await list.locator('a[href^="/r/"][href$="-x2"]').getAttribute('href')
    const offer = await page.request.get(href ?? '', { maxRedirects: 0 })
    expect(offer.status()).toBe(302)
    await page.goto('/montar/orcamento?orcamento=250000&modo=seguro')
    await expect(sheet(page)).toBeVisible()
    await expect(sheet(page).getByText(/ponha 2 unidades no carrinho/)).toHaveCount(0)
  })

  test('a lista diz o que fica fora da conta e leva ao guia de montagem', async ({ page }) => {
    await page.goto('/montar/orcamento?orcamento=200000')
    await sheet(page).getByRole('button', { name: /Antes de pagar/ }).click()
    const extras = sheet(page).locator('section').filter({ has: page.getByRole('heading', { name: 'O que não entra nesta conta' }) })
    for (const label of ['Frete:', 'Tela e acessórios:', 'Internet sem cabo:', 'Sistema:']) await expect(extras).toContainText(label)
    await sheet(page).getByRole('link', { name: 'Veja como montar o PC' }).click()
    await expect(page.getByRole('heading', { level: 1, name: 'Como montar um PC, passo a passo' })).toBeVisible()
  })

  test('imprimir leva só a lista de compras, em uma página', async ({ page }) => {
    await page.goto('/montar/orcamento?orcamento=400000')
    await expect(sheet(page)).toBeVisible()
    await expect(page.getByRole('button', { name: 'Imprimir ou PDF' })).toBeVisible()
    await page.emulateMedia({ media: 'print' })
    await expect(sheet(page).getByText('Total', { exact: true })).toBeVisible()
    await expect(sheet(page).getByText(/^Lista do Montaê/)).toBeVisible()
    await expect(page.getByRole('banner')).toBeHidden()
    await expect(page.getByRole('contentinfo')).toBeHidden()
    await expect(page.getByRole('button', { name: 'Editar na bancada' })).toBeHidden()
    const pdf = await page.pdf({ format: 'A4', preferCSSPageSize: false })
    expect(pdf.toString('latin1').match(/\/Type \/Page\b/g)).toHaveLength(1)
  })

  test('leva a configuração para a bancada, com desfazer', async ({ page, request }) => {
    const real = await realRecommend(request, 500_000)
    expect(real.configs.length, 'o catálogo de referência precisa de recomendação').toBeGreaterThan(0)
    await page.goto('/montar/orcamento?orcamento=500000')
    const bench = page.getByRole('complementary', { name: 'Bancada de montagem' })
    await showAll(page)
    await page.getByRole('button', { name: 'Levar para a bancada: Opção 1', exact: true }).click()
    const expectedParts = real.configs[0]?.id.split('|').length
    await expect(bench.getByText(`${expectedParts}/${expectedParts} peças`)).toBeVisible()
    await expect(bench.getByText('Montagem do Montaê, sem alterações')).toBeVisible()
    await expect(bench.getByRole('link', { name: real.configs[0]?.cpu.short_name })).toBeVisible()
    await bench.getByRole('button', { name: 'Desfazer' }).click()
    await expect(bench.getByText('0/8 peças')).toBeVisible()
  })
})

test.describe('Catálogo', () => {
  test('a página do processador diz que placas-mãe servem e monta um PC com ele', async ({ page }) => {
    await page.goto('/catalogo/cpu-amd-ryzen-3-3200g')
    const boards = page.getByRole('region', { name: 'Placas-mãe que servem' })
    await expect(boards.getByRole('link', { name: 'PCYes B450' })).toBeVisible()
    // A MSI só cita o 3200G em BIOS beta: não é confirmado, então não aparece.
    await expect(boards.getByRole('link', { name: 'Gigabyte A520M K V2' })).toBeVisible()
    await expect(boards.getByRole('link')).toHaveCount(2)
    await page.getByRole('link', { name: 'Montar um PC com esta peça' }).click()
    await expect(page.getByText('Completando com 1 peça escolhida')).toBeVisible()
    await page.getByRole('button', { name: 'R$ 3.000' }).click()
    await expect(sheet(page).getByRole('link', { name: 'Ryzen 3 3200G', exact: true })).toBeVisible()
  })

  test('pesquisa, abre detalhes e encontra a loja com a URL exata', async ({ page, request }) => {
    const errors = collectPageErrors(page)
    const { components, catalog } = await realCatalog(request)
    const target = components.find((component) => component.prices.length > 0 && component.component_type === 'cpu')
    if (!target) throw new Error('catálogo real sem CPU com preço')

    await page.goto('/catalogo')
    await expect(page.getByRole('tab', { name: /Todos/ })).toContainText(String(catalog.component_count))

    await page.getByLabel('Buscar').fill(target.id.replace('cpu-intel-xeon-', ''))
    await expect(page).toHaveURL(/q=/)
    await page.getByRole('link', { name: target.short_name, exact: true }).click()
    await expect(page).toHaveURL(new RegExp(`/catalogo/${target.id}$`))
    await expect(page.getByRole('heading', { level: 1, name: target.short_name })).toBeVisible()
    await expect(page.getByRole('heading', { name: 'Onde comprar' })).toBeVisible()
    await expect(page.getByRole('main')).toBeFocused()

    const offer = target.prices[0]
    const store = page.getByRole('link', { name: `Ver na loja ${offer?.store}` })
    await expect(store).toHaveAttribute('href', `/r/${offer?.id ?? ''}`)
    await expect(store).toHaveAttribute('target', '_blank')
    await expect(store).toHaveAttribute('rel', 'sponsored noopener')
    const redirect = await page.request.get(`/r/${offer?.id ?? ''}`, { maxRedirects: 0 })
    expect(redirect.status()).toBe(302)
    expect(redirect.headers()['location']).toBe(offer?.url)
    await expect(page.getByText(/você sai do Montaê/)).toBeVisible()
    // C-02: a oferta diz que é de coleta manual e quando foi verificada.
    await expect(page.getByText(/^Visto na loja · \d{2}\/\d{2}\/\d{4}/).first()).toBeVisible()
    await expect(page.getByRole('img', { name: /Desenho genérico: processador/ })).toHaveAttribute('src', /\/cpu\.svg$/)
    expect(errors).toEqual([])
  })

  test('a lista abre pelo que dá para montar, e o início promete a mesma quantidade', async ({ page, request }) => {
    const { components } = await realCatalog(request)
    const cpus = components.filter((component) => component.component_type === 'cpu')
    const ready = cpus.filter((component) => component.build_status === 'ready')
    expect(ready.length).toBeGreaterThan(0)
    const cards = page.getByRole('article')

    await page.goto('/')
    await page.getByRole('link', { name: `Processadores (${ready.length})` }).click()
    await expect(cards).toHaveCount(ready.length)
    await page.getByRole('button', { name: 'Limpar filtros' }).click()
    await expect(cards).toHaveCount(cpus.length)

    const cheapest = ready.reduce((best, component) => ((component.price_cents ?? Infinity) < (best.price_cents ?? Infinity) ? component : best))
    await expect(cards.first().getByRole('link').first()).toHaveText(cheapest.short_name)
    await expect(cards.first().getByText('Sem PC confirmado')).toHaveCount(0)
    const unconfirmed = cpus.filter((component) => component.build_status === 'unconfirmed')
    await expect(page.getByText('Sem PC confirmado', { exact: true })).toHaveCount(unconfirmed.length)
  })

  test('filtros e ordenação ficam na URL e sobrevivem ao recarregar', async ({ page }) => {
    await page.goto('/catalogo?tipo=psu')
    await page.getByLabel('Preço', { exact: true }).selectOption('com')
    await page.getByLabel('Ordenar por').selectOption('preco_desc')
    await expect(page).toHaveURL(/tipo=psu/)
    await expect(page).toHaveURL(/preco=com/)
    await expect(page).toHaveURL(/ordem=preco_desc/)
    const before = await page.getByRole('article').allInnerTexts()
    await page.reload()
    await expect(page.getByLabel('Preço', { exact: true })).toHaveValue('com')
    await expect(page.getByLabel('Ordenar por')).toHaveValue('preco_desc')
    await expect(page.getByRole('article')).toHaveCount(before.length)
    expect(await page.getByRole('article').allInnerTexts()).toEqual(before)
  })

  test('mostra 12 peças por vez, e voltar de uma peça mantém o lugar na lista', async ({ page, request }) => {
    const { catalog } = await realCatalog(request)
    await page.goto('/catalogo')
    const cards = page.getByRole('article')
    await expect(cards).toHaveCount(12)
    await page.getByRole('button', { name: 'Mostrar mais' }).click()
    await expect(cards).toHaveCount(24)
    await expect(page).toHaveURL(/\/catalogo\?mostrar=24$/)
    await expect(cards.nth(12).getByRole('link').first()).toBeFocused()

    const scrolled = await page.evaluate(() => window.scrollY)
    await cards.nth(12).getByRole('link').first().click()
    await expect(page.getByRole('heading', { name: 'Onde comprar' })).toBeVisible()
    await page.goBack()
    await expect(cards).toHaveCount(24)
    // A rolagem é animada: espera ela chegar.
    await expect.poll(async () => Math.abs((await page.evaluate(() => window.scrollY)) - scrolled)).toBeLessThan(200)

    for (let shown = 24; shown < catalog.component_count; shown += 12) await page.getByRole('button', { name: 'Mostrar mais' }).click()
    await expect(cards).toHaveCount(catalog.component_count)
    await expect(page.getByRole('button', { name: 'Mostrar mais' })).toHaveCount(0)
  })

  test('pesquisa sem resultado explica e permite limpar', async ({ page }) => {
    await page.goto('/catalogo?q=nao-existe-xyz')
    await expect(page.getByText('Nenhum componente com esses filtros')).toBeVisible()
    await page.getByRole('button', { name: 'Limpar filtros' }).first().click()
    await expect(page.getByRole('article').first()).toBeVisible()
  })

  test('as fotos de loja não são servidas pelo site', async ({ request, baseURL }) => {
    const response = await request.get(`${baseURL}/img/products/cpu-intel-xeon-e5-2650-v4.jpg`)
    expect(response.headers()['content-type'] ?? '').not.toContain('image')
  })
})

test.describe('Bancada', () => {
  test('adiciona, troca, remove e mantém durante a sessão', async ({ page }) => {
    const errors = collectPageErrors(page)
    const bench = page.getByRole('complementary', { name: 'Bancada de montagem' })

    await page.goto('/montar/pecas?tipo=psu&preco=com')
    await expect(page.getByRole('heading', { name: 'Montar por peças' })).toBeVisible()
    // O HTML do build abre em processadores; só depois de carregar é que vale a aba do endereço.
    await expect(page.getByRole('tab', { name: /Fontes/ })).toHaveAttribute('aria-selected', 'true')
    const adds = page.getByRole('button', { name: /^Adicionar à bancada: / })
    const firstName = ((await adds.first().getAttribute('aria-label')) ?? '').replace('Adicionar à bancada: ', '')
    await adds.first().click()
    await expect(bench.getByText('1/8 peças')).toBeVisible()
    await expect(bench.getByRole('link', { name: firstName })).toBeVisible()

    const replace = page.getByRole('button', { name: /^Substituir na bancada: / }).first()
    const secondName = ((await replace.getAttribute('aria-label')) ?? '').replace('Substituir na bancada: ', '')
    await replace.click()
    await expect(bench.getByRole('link', { name: secondName })).toBeVisible()
    await expect(bench.getByRole('link', { name: firstName })).toHaveCount(0)
    await expect(bench.getByText('1/8 peças')).toBeVisible()

    await page.getByRole('tab', { name: /Coolers/ }).click()
    await page.getByRole('button', { name: /^Adicionar à bancada: / }).first().click()
    await expect(bench.getByText('2/8 peças')).toBeVisible()
    await expect(page.getByRole('link', { name: 'Bancada: 2 peças escolhidas' })).toBeVisible()

    await page.reload()
    await expect(bench.getByText('2/8 peças')).toBeVisible()
    await expect(bench.getByRole('link', { name: secondName })).toBeVisible()

    await page.goto('/catalogo')
    await expect(bench.getByText('2/8 peças')).toBeVisible()
    await page.goto('/montar/orcamento')
    await expect(bench.getByText('2/8 peças')).toBeVisible()

    await bench.getByRole('button', { name: 'Remover fonte da bancada' }).click()
    await expect(bench.getByText('1/8 peças')).toBeVisible()
    await bench.getByRole('button', { name: 'Limpar bancada' }).click()
    await expect(bench.getByText('0/8 peças')).toBeVisible()
    await bench.getByRole('button', { name: 'Desfazer' }).click()
    await expect(bench.getByText('1/8 peças')).toBeVisible()
    expect(errors).toEqual([])
  })

  test('o motor aponta peças incompatíveis e reconhece uma montagem completa', async ({ page, request }) => {
    const { components } = await realCatalog(request)
    const { configs } = await realRecommend(request, 500_000, 10, LOOSE)
    const parts = new Map(components.map((component) => [component.id, component]))
    const chosen = (configs[0]?.id ?? '').split('|').map((id) => parts.get(id))
    const cpuSocket = chosen.find((component) => component?.component_type === 'cpu')?.socket
    const wrongBoard = components.find((component) => component.component_type === 'motherboard' && component.socket && component.socket !== cpuSocket)
    if (!wrongBoard || chosen.length < 6) throw new Error('o catálogo de referência mudou: o teste precisa de uma placa incompatível e de uma recomendação')
    const slots = Object.fromEntries(chosen.map((component) => [component?.component_type, component?.id]))
    const store = (value: Record<string, unknown>) =>
      page.evaluate((stored) => window.sessionStorage.setItem('montae.build', JSON.stringify({ version: 1, budgetCents: null, origin: { type: 'manual' }, slots: stored })), value)
    const bench = page.getByRole('complementary', { name: 'Bancada de montagem' })

    await page.goto('/')
    await store({ ...slots, motherboard: wrongBoard.id })
    await page.goto('/montar/pecas')
    await expect(bench.getByRole('paragraph').filter({ hasText: 'Há peças incompatíveis entre si' })).toBeVisible()
    await expect(bench.getByText(/O socket do processador e o da placa-mãe são diferentes/)).toBeVisible()

    await store(slots)
    await page.reload()
    await expect(bench.getByText('Peças compatíveis. Fonte adequada pela estimativa.')).toBeVisible()
  })

  test('a lista diz quais processadores servem na placa escolhida', async ({ page, request }) => {
    const { components } = await realCatalog(request)
    const board = components.find((component) => component.id === 'mb-pcyes-b450-pcyb450-rz564')
    if (!board) throw new Error('o catálogo de referência mudou: o teste precisa da PCYes B450')
    await page.goto('/montar/pecas?tipo=motherboard')
    await page.getByLabel('Buscar').fill(board.short_name)
    await page.getByRole('button', { name: `Adicionar à bancada: ${board.short_name}`, exact: true }).click()
    await page.goto('/montar/pecas?tipo=cpu')
    const row = (name: string) => page.getByRole('article').filter({ has: page.getByRole('link', { name, exact: true }) })
    await expect(row('Ryzen 3 3200G').getByText('Serve na sua montagem')).toBeVisible()
    await expect(row('Ryzen 5 7600').getByText('Não serve')).toBeVisible()
    await page.getByRole('button', { name: /^Esconder \d+ que não servem$/ }).click()
    await expect(row('Ryzen 5 7600')).toHaveCount(0)
    await expect(row('Ryzen 3 3200G')).toBeVisible()
  })

  test('peça esgotada aparece como indisponível, e o subtotal avisa', async ({ page, request }) => {
    const { components } = await realCatalog(request)
    const soldOut = components.find((component) => component.price_cents !== null && component.price_in_stock === false)
    if (!soldOut) throw new Error('o catálogo de referência precisa de uma oferta esgotada')
    await page.goto(`/montar/pecas?tipo=${soldOut.component_type}&preco=com`)
    await page.getByRole('button', { name: `Adicionar à bancada: ${soldOut.short_name}`, exact: true }).click()
    const bench = page.getByRole('complementary', { name: 'Bancada de montagem' })
    await expect(bench.getByRole('link', { name: soldOut.short_name })).toBeVisible()
    await expect(bench.getByText('Indisponível', { exact: true })).toBeVisible()
    await expect(bench.getByText(/Inclui 1 peça indisponível na última verificação/)).toBeVisible()
    await expect(bench.getByText(/^Preços vistos nas lojas desde /)).toBeVisible()
  })

  test('peça sem preço deixa o subtotal incompleto', async ({ page }) => {
    // O catálogo ativo só tem peças com preço; a resposta real é alterada para tirar o preço de uma CPU.
    await page.route('**/api/v1/catalog/components', async (route) => {
      const response = await route.fetch()
      const body = (await response.json()) as { components: Array<Record<string, unknown>> }
      const cpu = body.components.find((component) => component['component_type'] === 'cpu')
      if (cpu) {
        Object.assign(cpu, { price_cents: null, price_currency: null, price_store: null, price_source: null, price_url: null, price_updated_at: null, price_in_stock: null, price_note: null, price_origin: null, prices: [] })
      }
      await route.fulfill({ response, json: body })
    })
    const bench = page.getByRole('complementary', { name: 'Bancada de montagem' })
    await page.goto('/montar/pecas?tipo=cpu&preco=sem')
    await page.getByRole('button', { name: /^Adicionar à bancada: / }).first().click()
    await expect(bench.getByText('Sem preço', { exact: true })).toBeVisible()
    await expect(bench.getByText(/Subtotal incompleto: 1 peça sem preço registrado/)).toBeVisible()
  })

  test('dados antigos no armazenamento são descartados sem erro', async ({ page }) => {
    const errors = collectPageErrors(page)
    await page.goto('/')
    await page.evaluate(() => window.sessionStorage.setItem('montae.build', JSON.stringify({ version: 0, slots: { cpu: 7 } })))
    await page.goto('/catalogo')
    await expect(page.getByRole('complementary', { name: 'Bancada de montagem' }).getByText('0/8 peças')).toBeVisible()
    expect(errors).toEqual([])
  })

  test('marcar SSD, gabinete e fonte como já tenho derruba o total exatamente o preço deles', async ({ page, request }) => {
    const errors = collectPageErrors(page)
    const paid = await realRecommend(request, 500_000, 10, LOOSE)
    const first = paid.configs[0]
    if (!first?.total_price_cents) throw new Error('o catálogo de referência precisa de uma recomendação paga')
    const ids = first.id.split('|')
    const { components } = await realCatalog(request)
    const byId = new Map(components.map((component) => [component.id, component]))
    const ownedIds = ids.filter((id) => ['storage', 'case', 'psu'].includes(byId.get(id)?.component_type ?? ''))
    const mustIds = ids.filter((id) => !ownedIds.includes(id))
    expect(ownedIds).toHaveLength(3)
    const ownedSum = ownedIds.reduce((sum, id) => sum + (byId.get(id)?.price_cents ?? 0), 0)
    expect(ownedSum).toBeGreaterThan(0)

    // No motor: as mesmas peças, pagas vs. já tenho — a diferença é exatamente a soma das três.
    const mine = await realRecommend(request, 500_000, 10, { mustUseExisting: mustIds, ownedComponentIds: ownedIds })
    expect(mine.configs[0]?.id).toBe(first.id)
    expect(mine.configs[0]?.owned_component_ids).toEqual(expect.arrayContaining(ownedIds))
    expect(first.total_price_cents - (mine.configs[0]?.total_price_cents ?? 0)).toBe(ownedSum)
    const expectedTotal = mine.configs[0]?.total_price_cents ?? 0

    // Na tela: leva a montagem para a bancada, marca as três peças e abre a lista de compras.
    await page.goto(LOOSE_URL)
    const bench = page.getByRole('complementary', { name: 'Bancada de montagem' })
    await showAll(page)
    await page.getByRole('button', { name: 'Levar para a bancada: Opção 1', exact: true }).click()
    await expect(bench.getByText(`${ids.length}/${ids.length} peças`)).toBeVisible()
    await bench.getByRole('button', { name: 'Vou comprar: marcar armazenamento como já tenho' }).click()
    await bench.getByRole('button', { name: 'Vou comprar: marcar gabinete como já tenho' }).click()
    await bench.getByRole('button', { name: 'Vou comprar: marcar fonte como já tenho' }).click()
    await expect(bench.getByText('Falta comprar')).toBeVisible()
    await expect(bench).toContainText(brl(expectedTotal))
    await bench.getByRole('link', { name: 'Ver a lista de compras' }).click()

    await expect(page).toHaveURL(/\/montar\/lista\?/)
    const resultUrl = new URL(page.url())
    expect(resultUrl.searchParams.get('pecas')).toBe(mustIds.join(','))
    expect(resultUrl.searchParams.get('ja_tenho')).toBe(ownedIds.join(','))
    const list = page.getByRole('article', { name: 'Lista de compras' })
    await expect(list.getByText('Falta comprar')).toBeVisible()
    await expect(list).toContainText(brl(expectedTotal))
    await expect(list.getByText('Você já tem')).toHaveCount(3)
    await expect(list.getByRole('link', { name: /visto na / })).toHaveCount(ids.length - 3)
    // Não se troca o que a pessoa já tem.
    await expect(list.getByRole('button', { name: 'Trocar fonte' })).toHaveCount(0)
    expect(errors).toEqual([])
  })

  test('a ponte para o motor envia as peças da bancada como must_use_existing', async ({ page }) => {
    await page.goto('/montar/pecas?tipo=psu&preco=com')
    await page.getByRole('button', { name: /^Adicionar à bancada: / }).first().click()
    await page.getByRole('button', { name: 'Completar o resto por um valor' }).click()
    await page.getByLabel('Quanto você pretende gastar?').fill('5000')
    const requestPromise = page.waitForRequest((r) => r.url().includes('/mount/recommend'))
    await page.getByRole('button', { name: 'Completar montagem', exact: true }).click()
    const sent = await requestPromise
    expect(sent.postDataJSON().budget_cents).toBe(500_000)
    expect(sent.postDataJSON().must_use_existing).toHaveLength(1)
    await expect(page.getByText('Completando com 1 peça escolhida')).toBeVisible()
  })
})

test.describe('Rotas', () => {
  test.beforeEach(({ page }) => {
    collectPageErrors(page)
  })

  for (const [from, to] of [
    ['/montar', '/montar/orcamento'],
    ['/montar-orcamento', '/montar/orcamento'],
    ['/montar-manual', '/montar/pecas'],
  ] as const) {
    test(`${from} redireciona para ${to}`, async ({ page }) => {
      await page.goto(from)
      await expect(page).toHaveURL(new RegExp(`${to}$`))
    })
  }

  test('redirecionamento antigo preserva a query', async ({ page }) => {
    await page.goto('/montar-orcamento?orcamento=500000')
    await expect(page).toHaveURL(/\/montar\/orcamento\?orcamento=500000$/)
    await expect(sheet(page)).toBeVisible()
  })

  test('voltar e avançar refazem a tela com a query de cada endereço', async ({ page }) => {
    await page.goto('/montar/orcamento?orcamento=500000')
    await expect(sheet(page)).toBeVisible()
    await page.getByRole('navigation', { name: 'Navegação principal' }).getByRole('link', { name: 'Catálogo' }).click()
    await expect(page.getByRole('heading', { level: 1, name: 'Peças e preços' })).toBeVisible()
    await page.goBack()
    await expect(page).toHaveURL(/\/montar\/orcamento\?orcamento=500000$/)
    await expect(sheet(page)).toBeVisible()
    await page.goForward()
    await expect(page).toHaveURL(/\/catalogo$/)
    await expect(page.getByRole('heading', { level: 1, name: 'Peças e preços' })).toBeVisible()
  })

  test('página que não carrega mostra a tela de erro, com saída para o início', async ({ page }) => {
    // Acontece com quem está com o site aberto durante um deploy: o arquivo da página deixa de existir.
    await page.route('**/assets/Contact-*.js', (route) => route.abort())
    await page.goto('/contato')
    await expect(page.getByText('Algo falhou ao abrir esta página')).toBeVisible()
    await page.getByRole('link', { name: 'Voltar ao início' }).click()
    await expect(page).toHaveURL(/\/$/)
    await expect(page.getByRole('navigation', { name: 'Navegação principal' })).toBeVisible()
  })

  test('rota desconhecida tem página própria', async ({ page }) => {
    await page.goto('/nao-existe')
    await expect(page.getByRole('heading', { name: 'Esta página não existe' })).toBeVisible()
    await page.getByRole('link', { name: 'Ir para o início' }).click()
    await expect(page).toHaveURL(/\/$/)
  })

  test('como funciona explica o método e abre na âncora', async ({ page }) => {
    await page.goto('/como-funciona#fonte')
    await expect(page.getByRole('heading', { name: 'Como avaliamos a fonte' })).toBeVisible()
    await expect(page.getByRole('heading', { name: 'Como avaliamos a fonte' })).toBeInViewport()
    await expect(page.getByRole('heading', { name: 'O que ainda não fazemos' })).toBeAttached()
  })

  test('o teclado alcança o conteúdo pelo link de pular', async ({ page }) => {
    await page.goto('/')
    await expect(page.getByRole('heading', { level: 1 })).toBeVisible()
    await page.keyboard.press('Tab')
    const skip = page.getByRole('link', { name: 'Pular para o conteúdo' })
    await expect(skip).toBeFocused()
    await page.keyboard.press('Enter')
    await expect(page.getByRole('main')).toBeFocused()
  })
})

test.describe('Páginas de busca', () => {
  for (const budget of [100_000, 200_000, 300_000]) {
    test(`o guia de ${budget / 100} reais abre a mesma lista, com os preços de agora`, async ({ page }) => {
      const guide = guides.budgets.find((entry) => entry.budgetCents === budget)
      if (!guide) throw new Error('guia ausente')
      await page.goto('/')
      await page.getByRole('contentinfo').getByRole('link', { name: `PC até R$ ${(budget / 100).toLocaleString('pt-BR')}` }).click()
      await expect(page).toHaveURL(new RegExp(`/pc-ate-${budget / 100}-reais$`))
      await expect(page.locator('.parts li').first()).toContainText((guide.build.kit?.parts[0] ?? guide.build.parts[0])?.name ?? '')
      await page.getByRole('link', { name: 'Ver esta lista com os preços de agora' }).click()
      const list = page.getByRole('article', { name: 'Lista de compras' })
      await expect(list).toContainText(brl(guide.build.totalCents))
      await expect(list.getByRole('heading', { name: /^Tem risco/ })).toHaveCount((guide.build.kit?.risks.length ?? 0) > 0 ? 1 : 0)
    })
  }

  test('robots.txt, sitemap e og:image usam a URL pública', async ({ request }) => {
    expect(await (await request.get('/robots.txt')).text()).toContain('Disallow: /r/')
    const sitemap = await (await request.get('/sitemap.xml')).text()
    expect(sitemap).toContain('/pc-ate-2000-reais</loc>')
    expect(sitemap).toContain('/pc-ate-3000-reais</loc>')
    expect(sitemap).toContain('/pc-ate-4000-reais</loc>')
    expect(await (await request.get('/catalogo/cpu-amd-ryzen-5-5500')).text()).toContain('<title>Processador Ryzen 5 5500: preço e ficha')
    expect((await request.get('/og.png')).headers()['content-type']).toBe('image/png')
    expect(await (await request.get('/')).text()).toMatch(/property="og:image" content="https:\/\/[^"]+\/og\.png"/)
  })
})
