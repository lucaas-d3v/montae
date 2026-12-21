import { expect, test } from './fixtures.ts'
import { collectPageErrors, count, realCatalog, realRecommend } from './helpers.ts'

test.describe('Montagem por orçamento', () => {
  test('da home ao resultado de R$ 5.000, com os dados reais do motor', async ({ page, request }) => {
    const errors = collectPageErrors(page)
    const real = await realRecommend(request, 500_000)

    await page.goto('/')
    await expect(page.getByRole('heading', { level: 1, name: 'Monte seu PC com inteligência.' })).toBeVisible()
    await page.getByLabel('Quanto você pretende gastar?').fill('5.000')
    await page.getByRole('button', { name: 'Começar com orçamento' }).click()

    await expect(page).toHaveURL(/\/montar\/orcamento\?orcamento=500000$/)
    const recommended = page.getByRole('region', { name: /Recomendadas/ })
    await expect(recommended.getByRole('heading', { name: /Recomendadas/ })).toContainText(count(real.configs_pagination.total))
    const review = page.getByRole('region', { name: /Em revisão/ })
    await expect(review.getByRole('heading', { name: /Em revisão/ })).toContainText(count(real.review_candidates_pagination.total))

    if (real.configs_pagination.total > 0) {
      const first = real.configs[0]
      await expect(recommended.getByRole('article')).toHaveCount(real.configs.length)
      const card = recommended.getByRole('article', { name: 'Opção 1', exact: true })
      await expect(card.getByRole('link', { name: first?.cpu.name })).toBeVisible()
      await expect(card.getByText('Compatibilidade confirmada')).toBeVisible()
      await expect(card.getByText('Fonte adequada pela estimativa')).toBeVisible()
      await expect(card.getByText('Dentro do orçamento')).toBeVisible()
      await expect(page.getByText('Fonte confirmada')).toHaveCount(0)

      await card.getByRole('button', { name: 'Por que esta configuração?' }).click()
      await expect(card.getByText(`${first?.compatibility_checks[0]?.code}: ${first?.compatibility_checks[0]?.reason}`)).toBeVisible()
      await expect(card.getByText(`${first?.psu_assessment.required_watts} W exigidos de ${first?.psu_assessment.psu_watts} W nominais`)).toBeVisible()
      await expect(card.getByText(first?.psu_assessment.method ?? '', { exact: true })).toBeVisible()
      await expect(page).toHaveURL(/config=/)

      await page.reload()
      await expect(recommended.getByRole('article', { name: 'Opção 1', exact: true }).getByText('Verificações de compatibilidade')).toBeVisible()
    }

    await review.getByRole('button', { name: /em revisão/ }).click({ trial: real.configs_pagination.total === 0 })
    await expect(review.getByRole('article').first()).toBeVisible()
    await expect(review.getByText(real.review_candidates[0]?.review_reasons[0]?.message ?? '').first()).toBeVisible()
    expect(errors).toEqual([])
  })

  test('sem recomendação, explica e sugere um valor vindo do backend', async ({ page, request }) => {
    const real = await realRecommend(request, 100_000)
    await page.goto('/montar/orcamento?orcamento=100000')
    await expect(page.getByText('Nenhuma configuração recomendada para este orçamento')).toBeVisible()
    await expect(page.getByText(real.explanation ?? '')).toBeVisible()
    const review = page.getByRole('region', { name: /Em revisão/ })
    await expect(review.getByRole('article').first()).toBeVisible()

    const suggestion = page.getByRole('button', { name: /^Consultar com R\$/ })
    await expect(suggestion).toBeVisible()
    await suggestion.click()
    await expect(page).not.toHaveURL(/orcamento=100000/)
    await expect(page.getByRole('heading', { name: /Recomendadas/ })).toBeVisible()
  })

  test('valor inválido fica no navegador e o foco vai para o campo', async ({ page }) => {
    let called = false
    page.on('request', (request) => {
      if (request.url().includes('/mount/recommend')) called = true
    })
    await page.goto('/montar/orcamento')
    const input = page.getByLabel('Quanto você pretende gastar?')
    await input.fill('muito dinheiro')
    await page.getByRole('button', { name: 'Consultar o motor' }).click()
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
    const recommended = page.getByRole('region', { name: /Recomendadas/ })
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
    await expect(page.getByRole('heading', { name: /Recomendadas/ })).toBeVisible()
    const nav = page.getByRole('navigation', { name: 'Navegação principal' })
    await nav.getByRole('link', { name: 'Catálogo' }).click()
    await expect(page.getByRole('heading', { level: 1, name: 'Catálogo de componentes' })).toBeVisible()
    await nav.getByRole('link', { name: 'Orçamento' }).click()
    await expect(page).toHaveURL(/orcamento=500000/)
    await expect(page.getByRole('heading', { name: /Recomendadas/ })).toBeVisible()
  })

  test('leva a configuração para a bancada, com desfazer', async ({ page, request }) => {
    const real = await realRecommend(request, 500_000)
    expect(real.configs.length, 'o catálogo de referência precisa de recomendação').toBeGreaterThan(0)
    await page.goto('/montar/orcamento?orcamento=500000')
    const bench = page.getByRole('complementary', { name: 'Bancada de montagem' })
    await page.getByRole('button', { name: 'Levar para a bancada: Opção 1', exact: true }).click()
    await expect(bench.getByText('8/8 slots')).toBeVisible()
    await expect(bench.getByText('Configuração do motor, sem alterações')).toBeVisible()
    await expect(bench.getByRole('link', { name: real.configs[0]?.cpu.name })).toBeVisible()
    await bench.getByRole('button', { name: 'Desfazer' }).click()
    await expect(bench.getByText('0/8 slots')).toBeVisible()
  })
})

test.describe('Catálogo', () => {
  test('pesquisa, abre detalhes e encontra a loja com a URL exata', async ({ page, request }) => {
    const errors = collectPageErrors(page)
    const { components, catalog } = await realCatalog(request)
    const target = components.find((component) => component.prices.length > 0 && component.component_type === 'cpu')
    if (!target) throw new Error('catálogo real sem CPU com preço')

    await page.goto('/catalogo')
    await expect(page.getByRole('tab', { name: /Todos/ })).toContainText(String(catalog.component_count))

    await page.getByLabel('Buscar').fill(target.id.replace('cpu-intel-xeon-', ''))
    await expect(page).toHaveURL(/q=/)
    await page.getByRole('link', { name: target.name }).click()
    await expect(page).toHaveURL(new RegExp(`/catalogo/${target.id}$`))
    await expect(page.getByRole('heading', { level: 1, name: target.name })).toBeVisible()
    await expect(page.getByRole('heading', { name: 'Ofertas registradas' })).toBeVisible()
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
    await expect(page.getByText(/^Coleta manual · verificado em \d{2}\/\d{2}\/\d{4}/).first()).toBeVisible()
    await expect(page.getByRole('img', { name: /Ilustração da categoria/ })).toHaveAttribute('src', /fallback-cpu\.svg$/)
    expect(errors).toEqual([])
  })

  test('filtros e ordenação ficam na URL e sobrevivem ao recarregar', async ({ page }) => {
    await page.goto('/catalogo?tipo=psu')
    await page.getByLabel('Preço registrado').selectOption('com')
    await page.getByLabel('Ordenar por').selectOption('preco_desc')
    await expect(page).toHaveURL(/tipo=psu/)
    await expect(page).toHaveURL(/preco=com/)
    await expect(page).toHaveURL(/ordem=preco_desc/)
    const before = await page.getByRole('article').allInnerTexts()
    await page.reload()
    await expect(page.getByLabel('Preço registrado')).toHaveValue('com')
    await expect(page.getByLabel('Ordenar por')).toHaveValue('preco_desc')
    await expect(page.getByRole('article')).toHaveCount(before.length)
    expect(await page.getByRole('article').allInnerTexts()).toEqual(before)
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
    await expect(page.getByText('O motor verifica as peças enquanto você escolhe')).toBeVisible()
    const adds = page.getByRole('button', { name: /^Adicionar à bancada: / })
    const firstName = ((await adds.first().getAttribute('aria-label')) ?? '').replace('Adicionar à bancada: ', '')
    await adds.first().click()
    await expect(bench.getByText('1/8 slots')).toBeVisible()
    await expect(bench.getByRole('link', { name: firstName })).toBeVisible()

    const replace = page.getByRole('button', { name: /^Substituir na bancada: / }).first()
    const secondName = ((await replace.getAttribute('aria-label')) ?? '').replace('Substituir na bancada: ', '')
    await replace.click()
    await expect(bench.getByRole('link', { name: secondName })).toBeVisible()
    await expect(bench.getByRole('link', { name: firstName })).toHaveCount(0)
    await expect(bench.getByText('1/8 slots')).toBeVisible()

    await page.getByRole('tab', { name: /Coolers/ }).click()
    await page.getByRole('button', { name: /^Adicionar à bancada: / }).first().click()
    await expect(bench.getByText('2/8 slots')).toBeVisible()
    await expect(page.getByRole('link', { name: 'Bancada 2/8: slots preenchidos' })).toBeVisible()

    await page.reload()
    await expect(bench.getByText('2/8 slots')).toBeVisible()
    await expect(bench.getByRole('link', { name: secondName })).toBeVisible()

    await page.goto('/catalogo')
    await expect(bench.getByText('2/8 slots')).toBeVisible()
    await page.goto('/montar/orcamento')
    await expect(bench.getByText('2/8 slots')).toBeVisible()

    await bench.getByRole('button', { name: 'Remover fonte da bancada' }).click()
    await expect(bench.getByText('1/8 slots')).toBeVisible()
    await bench.getByRole('button', { name: 'Limpar bancada' }).click()
    await expect(bench.getByText('0/8 slots')).toBeVisible()
    await bench.getByRole('button', { name: 'Desfazer' }).click()
    await expect(bench.getByText('1/8 slots')).toBeVisible()
    expect(errors).toEqual([])
  })

  test('o motor aponta peças incompatíveis e reconhece uma montagem completa', async ({ page, request }) => {
    const { components } = await realCatalog(request)
    const { configs } = await realRecommend(request, 500_000)
    const parts = new Map(components.map((component) => [component.id, component]))
    const chosen = (configs[0]?.id ?? '').split('|').map((id) => parts.get(id))
    const cpuSocket = chosen.find((component) => component?.component_type === 'cpu')?.socket
    const wrongBoard = components.find((component) => component.component_type === 'motherboard' && component.socket && component.socket !== cpuSocket)
    if (!wrongBoard || chosen.length < 7) throw new Error('o catálogo de referência mudou: o teste precisa de uma placa incompatível e de uma recomendação')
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

  test('peça esgotada aparece como indisponível, e o subtotal avisa', async ({ page, request }) => {
    const { components } = await realCatalog(request)
    const soldOut = components.find((component) => component.price_cents !== null && component.price_in_stock === false)
    if (!soldOut) throw new Error('o catálogo de referência precisa de uma oferta esgotada')
    await page.goto(`/montar/pecas?tipo=${soldOut.component_type}&preco=com`)
    await page.getByRole('button', { name: `Adicionar à bancada: ${soldOut.name}`, exact: true }).click()
    const bench = page.getByRole('complementary', { name: 'Bancada de montagem' })
    await expect(bench.getByRole('link', { name: soldOut.name })).toBeVisible()
    await expect(bench.getByText('Indisponível', { exact: true })).toBeVisible()
    await expect(bench.getByText(/Inclui 1 peça indisponível na última verificação/)).toBeVisible()
    await expect(bench.getByText(/^Coleta manual · verificado em/)).toBeVisible()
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
    await expect(page.getByRole('complementary', { name: 'Bancada de montagem' }).getByText('0/8 slots')).toBeVisible()
    expect(errors).toEqual([])
  })

  test('a ponte para o motor envia as peças da bancada como must_use_existing', async ({ page }) => {
    await page.goto('/montar/pecas?tipo=psu&preco=com')
    await page.getByRole('button', { name: /^Adicionar à bancada: / }).first().click()
    await page.getByRole('button', { name: 'Completar a montagem com o motor' }).click()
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
    await expect(page.getByRole('heading', { name: /Recomendadas/ })).toBeVisible()
  })

  test('rota desconhecida tem página própria', async ({ page }) => {
    await page.goto('/nao-existe')
    await expect(page.getByRole('heading', { name: 'Esta página não existe' })).toBeVisible()
    await page.getByRole('link', { name: 'Ir para o início' }).click()
    await expect(page).toHaveURL(/\/$/)
  })

  test('como funciona explica o método e abre na âncora', async ({ page }) => {
    await page.goto('/como-funciona#fonte')
    await expect(page.getByRole('heading', { name: /psu-v1/ })).toBeVisible()
    await expect(page.getByRole('heading', { name: /psu-v1/ })).toBeInViewport()
    await expect(page.getByRole('heading', { name: 'Limitações atuais' })).toBeAttached()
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
  for (const budget of [400_000, 500_000]) {
    test(`o guia de ${budget / 100} reais mostra a montagem do motor e abre na consulta`, async ({ page, request }) => {
      const real = await realRecommend(request, budget)
      await page.goto('/')
      await page.getByRole('contentinfo').getByRole('link', { name: `PC até R$ ${budget / 100_000}.000` }).click()
      await expect(page).toHaveURL(new RegExp(`/pc-ate-${budget / 100}-reais$`))
      await expect(page.getByText(`${count(real.configs_pagination.total)} montagens recomendadas`)).toBeVisible()
      await expect(page.locator('.parts li').first()).toContainText(real.configs[0]?.cpu.name ?? 'sem recomendação')
      await page.getByRole('link', { name: 'Abrir esta montagem no Montaê' }).click()
      await expect(page.getByRole('region', { name: /Recomendadas/ }).getByRole('article')).toHaveCount(1)
    })
  }

  test('robots.txt, sitemap e og:image usam a URL pública', async ({ request }) => {
    expect(await (await request.get('/robots.txt')).text()).toContain('Disallow: /r/')
    expect(await (await request.get('/sitemap.xml')).text()).toContain('/pc-ate-4000-reais</loc>')
    expect(await (await request.get('/')).text()).toMatch(/property="og:image" content="https:\/\/[^"]+\/apple-touch-icon\.png"/)
  })
})
