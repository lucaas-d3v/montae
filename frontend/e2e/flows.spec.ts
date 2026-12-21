import { expect, test } from '@playwright/test'
import { BACKEND, collectPageErrors, count, realCatalog, realRecommend } from './helpers.ts'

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
    expect(real.generated_total).toBe(real.configs_pagination.total + real.review_candidates_pagination.total)
    await expect(page.getByText(/A busca parou no limite de combinações/)).toHaveCount(real.limit_reached ? 1 : 0)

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
    test.skip(real.configs.length < 3, 'o catálogo atual não tem recomendações suficientes')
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
    test.skip(real.configs_pagination.total <= 10, 'há só uma página de recomendadas')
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
    test.skip(real.configs.length === 0, 'sem recomendações no catálogo atual')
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
  test('pesquisa, abre detalhes e sai para a loja pelo redirecionamento', async ({ page, request }) => {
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
    if (!offer?.url) throw new Error('a CPU escolhida precisa de oferta com URL')
    const store = page.getByRole('link', { name: `Ver na loja ${offer.store}` })
    await expect(store).toHaveAttribute('href', `/r/${offer.id}`)
    await expect(store).toHaveAttribute('target', '_blank')
    await expect(store).toHaveAttribute('rel', 'sponsored noopener')
    await expect(page.getByText(/você sai do Montaê/)).toBeVisible()
    await expect(page.getByRole('main').getByText(/pode receber comissão/)).toBeVisible()
    await expect(page.getByRole('contentinfo').getByText(/pode receber comissão/)).toBeVisible()

    // O redirecionamento é do backend real: 302 para a URL exata do anúncio, sem cache.
    const redirect = await request.get(`${BACKEND}/r/${offer.id}`, { maxRedirects: 0 })
    expect(redirect.status()).toBe(302)
    expect(redirect.headers()['location']).toBe(offer.url)
    expect(redirect.headers()['cache-control']).toBe('no-store')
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
    await expect(page.getByText('Compatibilidade não verificada. Peça ao motor para avaliar estas peças.').first()).toBeVisible()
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

  test('peça sem preço deixa o subtotal incompleto', async ({ page }) => {
    // O catálogo ativo só tem peças com preço; a resposta real é alterada para tirar o preço de uma CPU.
    await page.route('**/api/v1/catalog/components', async (route) => {
      const response = await route.fetch()
      const body = await response.json()
      const cpu = body.components.find((component: { component_type: string }) => component.component_type === 'cpu')
      Object.assign(cpu, { price_cents: null, price_currency: null, price_store: null, price_source: null, price_url: null, price_updated_at: null, price_in_stock: null, price_note: null, price_freshness: null, prices: [] })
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

  test('completa a montagem com a peça da bancada e o aviso some', async ({ page }) => {
    await page.goto('/montar/pecas?tipo=psu&preco=com')
    await page.getByRole('button', { name: /^Adicionar à bancada: / }).first().click()
    await page.getByRole('button', { name: 'Completar a montagem com o motor' }).click()
    await page.getByLabel('Quanto você pretende gastar?').fill('5000')
    const responsePromise = page.waitForResponse((r) => r.url().includes('/mount/recommend'))
    await page.getByRole('button', { name: 'Completar montagem', exact: true }).click()
    const response = await responsePromise
    const pins = response.request().postDataJSON().must_use_existing as string[]
    expect(pins).toHaveLength(1)
    const body = (await response.json()) as { configs: { psu: { id: string } }[]; review_candidates: { psu: { id: string } }[] }
    const builds = [...body.configs, ...body.review_candidates]
    expect(builds.length).toBeGreaterThan(0)
    expect(builds.every((build) => build.psu.id === pins[0])).toBe(true)
    await expect(page.getByText('A peça escolhida é obrigatória nesta consulta')).toBeVisible()
    await expect(page.getByText('Peças avaliadas pelo motor')).toBeVisible()
    await expect(page.getByText('Compatibilidade não verificada', { exact: false })).toHaveCount(0)
  })

  test('peças incompatíveis: o motor explica que não há montagem', async ({ page, request }) => {
    const { components } = await realCatalog(request)
    const cpu = components.find((part) => part.component_type === 'cpu' && part.socket)
    const board = components.find((part) => part.component_type === 'motherboard' && part.socket && part.socket !== cpu?.socket)
    await page.goto(`/montar/orcamento?orcamento=500000&pecas=${cpu?.id},${board?.id}`)
    await expect(page.getByText('Nenhuma montagem compatível usa todas as peças escolhidas.')).toBeVisible()
    await page.getByRole('button', { name: 'Consultar sem as peças' }).click()
    await expect(page.getByRole('heading', { name: /Recomendadas/ })).toBeVisible()
  })

  test('peça sem preço fixada vai para revisão, sem total', async ({ page, request }) => {
    // O catálogo ativo só tem peças com preço: a resposta real é alterada para tirar o preço da peça.
    const { components } = await realCatalog(request)
    const pin = components.find((part) => part.component_type === 'psu')?.id ?? ''
    await page.route('**/api/v1/mount/recommend**', async (route) => {
      const response = await route.fetch()
      const body = await response.json()
      const source = body.review_candidates[0] ?? { ...body.configs[0], review_reasons: [] }
      const config = {
        ...source,
        total_price_cents: null,
        financial_status: 'indeterminate',
        recommendation_status: 'review',
        missing_price_component_ids: [pin],
        review_reasons: [{ code: 'cost_indeterminate', message: `Sem preço: ${pin}.`, rule: null, component_ids: [pin] }],
      }
      await route.fulfill({
        response,
        json: {
          ...body,
          configs: [],
          configs_pagination: { ...body.configs_pagination, total: 0, total_pages: 0, has_next: false, next_page: null },
          review_candidates: [config],
          review_candidates_pagination: { ...body.review_candidates_pagination, total: 1, total_pages: 1, has_next: false, next_page: null },
          explanation: 'Nenhuma configuração recomendada.',
        },
      })
    })
    await page.goto(`/montar/orcamento?orcamento=500000&pecas=${pin}`)
    await expect(page.getByText('Nenhuma configuração recomendada para este orçamento')).toBeVisible()
    await expect(page.getByRole('region', { name: /Em revisão/ }).getByRole('article')).toHaveCount(1)
  })

  test('montagem completa só com peças fixadas é avaliada sozinha', async ({ page }) => {
    await page.goto('/montar/orcamento?orcamento=500000')
    await page.getByRole('button', { name: 'Levar para a bancada: Opção 1', exact: true }).click()
    await page.getByRole('link', { name: 'Ver a avaliação do motor' }).click()
    await expect(page).toHaveURL(/pecas=/)
    await expect(page.getByRole('region', { name: /Recomendadas/ }).getByRole('article')).toHaveCount(1)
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
    await page.goto('/montar-orcamento?orcamento=300000')
    await expect(page).toHaveURL(/\/montar\/orcamento\?orcamento=300000$/)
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
  test('mostram a mesma montagem que o motor recomenda e abrem na bancada', async ({ page, request }) => {
    const real = await realRecommend(request, 500_000)
    await page.goto('/pc-ate-5000-reais')
    await expect(page.getByRole('heading', { level: 1, name: /^PC até R\$ 5\.000/ })).toBeVisible()
    await expect(page.locator('.parts li').first()).toContainText(real.configs[0]?.cpu.name ?? 'sem recomendação')
    await page.getByRole('link', { name: 'Abrir esta montagem no Montaê' }).click()
    await expect(page.getByRole('region', { name: /Recomendadas/ }).getByRole('article')).toHaveCount(1)
  })

  test('sem analytics configurado, nenhum script de medição é carregado', async ({ page }) => {
    await page.goto('/')
    await expect(page.locator('script[data-website-id]')).toHaveCount(0)
  })
})
