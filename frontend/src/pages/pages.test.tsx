import { act, screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { RouterProvider, createMemoryRouter } from 'react-router-dom'
import { render } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { routes } from '../app/router'
import { BuildProvider } from '../features/build/BuildProvider'
import { createBuildStore } from '../features/build/buildStore'
import { INITIAL_SNAPSHOT } from '../features/build/buildReducer'
import { MANUAL_NOTICE } from '../features/build/manualNotice'
import catalogFixture from '../test/fixtures/catalog.json'
import catalogUnavailable from '../test/fixtures/catalog-unavailable.json'
import errorNoConfig from '../test/fixtures/error-no-config-match.json'
import errorValidation from '../test/fixtures/error-validation.json'
import recommendFixture from '../test/fixtures/recommend-500000.json'
import reviewFixture from '../test/fixtures/recommend-100000-review-only.json'
import { parseRecommendResponse } from '../api/guards'
import { suggestBudget } from '../features/recommend/configHelpers'
import { formatBRL } from '../lib/money'
import { jsonResponse, renderRoute, resetStores, stubApi } from '../test/helpers'
import { Component as BudgetPage } from './Budget'
import { Component as CatalogPage } from './Catalog'
import { Component as ComponentDetailPage } from './ComponentDetail'
import { Component as HomePage } from './Home'
import { Component as MethodPage } from './Method'
import { Component as PartsPage } from './Parts'

beforeEach(() => resetStores())
afterEach(() => vi.unstubAllGlobals())

function location(): string {
  return screen.getByTestId('location').textContent ?? ''
}

function recommendBody(call: [RequestInfo | URL, RequestInit?] | undefined): unknown {
  return JSON.parse(String(call?.[1]?.body))
}

describe('Montagem por orçamento', () => {
  it('sem orçamento na URL, não consulta o motor', () => {
    const fetchMock = stubApi()
    renderRoute(<BudgetPage />, { path: '/montar/orcamento' })
    expect(screen.getByText('Como ler os resultados')).toBeTruthy()
    expect(fetchMock.mock.calls.some(([url]) => String(url).includes('recommend'))).toBe(false)
  })

  it('converte para centavos, envia só o necessário e guarda na URL e na bancada', async () => {
    const fetchMock = stubApi({ recommend: () => jsonResponse(recommendFixture) })
    const { store } = renderRoute(<BudgetPage />, { path: '/montar/orcamento' })
    await userEvent.type(screen.getByLabelText('Quanto você pretende gastar?'), '3.000,00')
    await userEvent.click(screen.getByRole('button', { name: 'Consultar o motor' }))
    await screen.findByRole('heading', { name: /Recomendadas/ })
    const call = fetchMock.mock.calls.find(([url]) => String(url).includes('recommend'))
    expect(String(call?.[0])).toContain('config_page=1')
    expect(String(call?.[0])).toContain('review_page=1')
    expect(recommendBody(call)).toEqual({ budget_cents: 300_000 })
    expect(location()).toBe('/montar/orcamento?orcamento=300000')
    expect(store.getState().budgetCents).toBe(300_000)
  })

  it('valor inválido não chega ao backend e aponta o campo', async () => {
    const fetchMock = stubApi()
    renderRoute(<BudgetPage />, { path: '/montar/orcamento' })
    const input = screen.getByLabelText('Quanto você pretende gastar?')
    await userEvent.type(input, 'muito')
    await userEvent.click(screen.getByRole('button', { name: 'Consultar o motor' }))
    expect(screen.getByRole('alert').textContent).toContain('Informe um valor em reais')
    expect(input.getAttribute('aria-invalid')).toBe('true')
    expect(document.activeElement).toBe(input)
    expect(fetchMock.mock.calls.some(([url]) => String(url).includes('recommend'))).toBe(false)
  })

  it('atalho de orçamento consulta direto', async () => {
    const fetchMock = stubApi({ recommend: () => jsonResponse(recommendFixture) })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento' })
    await userEvent.click(screen.getByRole('button', { name: 'R$ 2.500' }))
    await screen.findByRole('heading', { name: /Recomendadas/ })
    expect(recommendBody(fetchMock.mock.calls.find(([url]) => String(url).includes('recommend')))).toEqual({ budget_cents: 250_000 })
  })

  it('separa recomendadas de revisão, com totais reais da API', async () => {
    stubApi({ recommend: () => jsonResponse(recommendFixture) })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=500000' })
    const recommended = await screen.findByRole('region', { name: /Recomendadas/ })
    expect(within(recommended).getAllByRole('article')).toHaveLength(recommendFixture.configs.length)
    expect(within(recommended).getByText(recommendFixture.configs_pagination.total.toLocaleString('pt-BR'))).toBeTruthy()
    // A fixture real atinge o limite de combinações; a página avisa.
    expect(recommendFixture.limit_reached).toBe(true)
    expect(screen.getByText(/A busca parou no limite de combinações/)).toBeTruthy()
    const review = screen.getByRole('region', { name: /Em revisão/ })
    expect(within(review).queryByRole('article')).toBeNull()
    await userEvent.click(within(review).getByRole('button', { name: 'Mostrar em revisão' }))
    expect(within(review).getAllByRole('article')).toHaveLength(recommendFixture.review_candidates.length)
    expect(within(review).getAllByText('Em revisão').length).toBeGreaterThan(0)
  })

  it('sem recomendações: mostra a explicação da API, abre a revisão e sugere valor vindo do backend', async () => {
    const fetchMock = stubApi({ recommend: () => jsonResponse(reviewFixture) })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=100000' })
    expect(await screen.findByText('Nenhuma configuração recomendada para este orçamento')).toBeTruthy()
    expect(screen.getByText(String(reviewFixture.explanation))).toBeTruthy()
    const review = screen.getByRole('region', { name: /Em revisão/ })
    expect(within(review).getAllByRole('article').length).toBeGreaterThan(0)
    const expected = suggestBudget(parseRecommendResponse(reviewFixture).review_candidates)
    if (!expected) throw new Error('fixture sem candidato acima do orçamento')
    const suggestion = await screen.findByRole('button', { name: /^Consultar com R\$/ })
    expect(suggestion.textContent).toContain(formatBRL(expected.cents))
    await userEvent.click(suggestion)
    await waitFor(() => expect(location()).toBe(`/montar/orcamento?orcamento=${expected.cents}`))
    await waitFor(() => expect(fetchMock.mock.calls.filter(([url]) => String(url).includes('recommend')).length).toBeGreaterThanOrEqual(2))
  })

  it('NO_CONFIG_MATCH lê message e details do contrato e leva ao catálogo', async () => {
    stubApi({ recommend: () => jsonResponse(errorNoConfig, 422) })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=500000' })
    expect(await screen.findByText(errorNoConfig.message)).toBeTruthy()
    await userEvent.click(screen.getByRole('button', { name: 'Detalhes técnicos' }))
    expect(screen.getByText(errorNoConfig.details)).toBeTruthy()
    expect(screen.getByRole('link', { name: 'Ver o catálogo' })).toBeTruthy()
  })

  it('VALIDATION_ERROR do backend marca o campo', async () => {
    stubApi({ recommend: () => jsonResponse(errorValidation, 422) })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=1' })
    expect(await screen.findByText('Informe um valor maior ou igual a zero.')).toBeTruthy()
    expect(screen.getByLabelText('Quanto você pretende gastar?').getAttribute('aria-invalid')).toBe('true')
  })

  it('erro de rede explica e recupera com nova tentativa', async () => {
    let online = false
    stubApi({
      recommend: () => {
        if (!online) throw new TypeError('failed to fetch')
        return jsonResponse(recommendFixture)
      },
    })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=500000' })
    expect(await screen.findByText('Não conseguimos falar com o motor do Montaê')).toBeTruthy()
    online = true
    await userEvent.click(screen.getByRole('button', { name: 'Tentar novamente' }))
    expect(await screen.findByRole('heading', { name: /Recomendadas/ })).toBeTruthy()
  })

  it('resposta fora do contrato vira erro controlado, sem quebrar a página', async () => {
    stubApi({ recommend: () => jsonResponse({ configs: 'nada' }) })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=500000' })
    expect(await screen.findByText('O motor respondeu de forma inesperada')).toBeTruthy()
    expect(screen.getByRole('heading', { name: 'Montagem por orçamento' })).toBeTruthy()
  })

  it('a paginação e a configuração expandida ficam na URL', async () => {
    const fetchMock = stubApi({ recommend: () => jsonResponse(recommendFixture) })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=500000' })
    const recommended = await screen.findByRole('region', { name: /Recomendadas/ })
    await userEvent.click(within(recommended).getAllByRole('button', { name: 'Por que esta configuração?' })[0] as HTMLElement)
    expect(location()).toContain(`config=${encodeURIComponent(recommendFixture.configs[0]?.id ?? '')}`)
    await userEvent.click(within(recommended).getByRole('button', { name: 'Próxima' }))
    await waitFor(() => expect(location()).toContain('config_page=2'))
    await waitFor(() => expect(fetchMock.mock.calls.some(([url]) => String(url).includes('config_page=2'))).toBe(true))
  })

  it('abre direto a configuração indicada no link', async () => {
    stubApi({ recommend: () => jsonResponse(recommendFixture) })
    const id = recommendFixture.configs[1]?.id ?? ''
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: `/montar/orcamento?orcamento=500000&config=${encodeURIComponent(id)}` })
    const card = await screen.findByRole('article', { name: 'Opção 2' })
    expect(within(card).getByRole('button', { name: 'Por que esta configuração?' }).getAttribute('aria-expanded')).toBe('true')
    expect(within(card).getByText('Verificações de compatibilidade')).toBeTruthy()
  })

  it('leva a configuração para a bancada e compara até duas', async () => {
    stubApi({ recommend: () => jsonResponse(recommendFixture) })
    const { store } = renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=500000' })
    await userEvent.click(await screen.findByRole('button', { name: /^Levar para a bancada: Opção 1$/ }))
    const first = recommendFixture.configs[0]
    expect(store.getState().slots.cpu).toBe(first?.cpu.id)
    expect(store.getState().origin).toEqual({ type: 'config', configId: first?.id, budgetCents: 500_000 })

    await userEvent.click(screen.getByRole('button', { name: 'Comparar: Opção 1' }))
    await userEvent.click(screen.getByRole('button', { name: 'Comparar: Opção 2' }))
    expect(screen.getByRole('region', { name: 'Comparação de configurações' })).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Comparar: Opção 3' })).toHaveProperty('disabled', true)
    expect(screen.getByText('Duas configurações lado a lado')).toBeTruthy()
  })

  it('envia as peças da bancada como requisito quando a pessoa pede e registra a avaliação', async () => {
    const first = recommendFixture.configs[0]
    const id = first?.cpu.id ?? ''
    const fetchMock = stubApi({ recommend: () => jsonResponse(recommendFixture) })
    const { store } = renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=500000', build: { slots: { cpu: id } } })
    await userEvent.click(await screen.findByRole('button', { name: 'Usar as peças da bancada' }))
    expect(location()).toBe(`/montar/orcamento?orcamento=500000&pecas=${id}`)
    expect(await screen.findByText('A peça escolhida é obrigatória nesta consulta')).toBeTruthy()
    const call = fetchMock.mock.calls.findLast(([url]) => String(url).includes('recommend'))
    expect(recommendBody(call)).toEqual({ budget_cents: 500_000, must_use_existing: [id] })
    await waitFor(() => expect(store.getState().evaluatedBudget).toBe(500_000))
  })

  it('registra uma recomendação por consulta, sem contar a paginação', async () => {
    const track = vi.fn()
    window.umami = { track }
    stubApi({ recommend: () => jsonResponse(recommendFixture) })
    const { router } = renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=500000' })
    await waitFor(() => expect(track).toHaveBeenCalledTimes(1))
    await act(() => router.navigate('/montar/orcamento?orcamento=500000&config_page=2'))
    await screen.findByRole('region', { name: /Recomendadas/ })
    expect(track.mock.calls).toEqual([['recomendacao', { faixa: 'R$ 5.000 a R$ 5.999' }]])
    delete window.umami
  })

  it('peças sem montagem possível: explica e permite consultar sem elas', async () => {
    const message = 'Nenhuma montagem compatível usa todas as peças escolhidas.'
    stubApi({ recommend: () => jsonResponse({ error_code: 'NO_CONFIG_MATCH', message, details: 'x' }, 422) })
    const { store } = renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=500000&pecas=a,b', build: { slots: { cpu: 'a', psu: 'b' } } })
    expect(await screen.findByText(message)).toBeTruthy()
    expect(store.getState().evaluatedBudget).toBe(500_000)
    await userEvent.click(screen.getByRole('button', { name: 'Consultar sem as peças' }))
    expect(location()).toBe('/montar/orcamento?orcamento=500000')
  })
})

describe('Catálogo', () => {
  it('não usa a contagem fixa: tudo vem da API', async () => {
    stubApi()
    renderRoute(<CatalogPage />, { path: '/catalogo' })
    const tab = await screen.findByRole('tab', { name: /Todos/ })
    expect(tab.textContent).toContain(String(catalogFixture.components.length))
    expect(screen.getByText(/componentes encontrados/).textContent).toContain(String(catalogFixture.components.length))
  })

  it('oferece só categorias presentes nos dados', async () => {
    const { components, catalog, explanation } = catalogFixture
    stubApi({ catalog: () => jsonResponse({ components: components.filter((component) => component.component_type === 'gpu'), catalog, explanation }) })
    renderRoute(<CatalogPage />, { path: '/catalogo' })
    await screen.findByRole('tab', { name: /Placas de vídeo/ })
    expect(screen.queryByRole('tab', { name: /Processadores/ })).toBeNull()
  })

  it('busca e filtra sincronizando com a URL', async () => {
    stubApi()
    renderRoute(<CatalogPage />, { path: '/catalogo', route: '/catalogo?tipo=cpu' })
    const search = await screen.findByLabelText('Buscar')
    await userEvent.type(search, 'E5-2650 v4')
    await waitFor(() => expect(location()).toContain('q=E5-2650'))
    expect(screen.getByRole('link', { name: /E5-2650 V4 30MB/ })).toBeTruthy()
    expect(screen.queryByRole('link', { name: /E3-1220 v2/ })).toBeNull()

    await userEvent.clear(search)
    await userEvent.selectOptions(screen.getByLabelText('Preço registrado'), 'com')
    await waitFor(() => expect(location()).toContain('preco=com'))
    await userEvent.selectOptions(screen.getByLabelText('Ordenar por'), 'preco_asc')
    await waitFor(() => expect(location()).toContain('ordem=preco_asc'))
    const prices = screen.getAllByRole('article').map((article) => within(article).getByText(/^R\$/).textContent)
    const cpuPrices = catalogFixture.components.filter((component) => component.component_type === 'cpu' && component.price_cents !== null).map((component) => component.price_cents as number)
    expect(prices).toHaveLength(cpuPrices.length)
    expect(prices[0]).toBe(formatBRL(Math.min(...cpuPrices)))

    await userEvent.click(screen.getAllByRole('button', { name: 'Limpar filtros' })[0] as HTMLElement)
    await waitFor(() => expect(location()).not.toContain('preco='))
    expect(location()).toContain('tipo=cpu')
  })

  it('restaura os filtros a partir da URL', async () => {
    stubApi()
    renderRoute(<CatalogPage />, { path: '/catalogo', route: '/catalogo?tipo=psu&potencia=650&preco=com' })
    const select = await screen.findByLabelText<HTMLSelectElement>('Potência')
    expect(select.value).toBe('650')
    for (const article of screen.getAllByRole('article')) expect(within(article).getByText(/650/, { selector: 'li' })).toBeTruthy()
  })

  it('pesquisa sem resultado explica e permite limpar', async () => {
    stubApi()
    renderRoute(<CatalogPage />, { path: '/catalogo', route: '/catalogo?q=inexistente-xyz' })
    expect(await screen.findByText('Nenhum componente com esses filtros')).toBeTruthy()
    await userEvent.click(screen.getAllByRole('button', { name: 'Limpar filtros' })[0] as HTMLElement)
    expect(screen.queryByText('Nenhum componente com esses filtros')).toBeNull()
  })

  it('catálogo indisponível: explica, com o caminho do servidor só nos detalhes', async () => {
    stubApi({ catalog: () => jsonResponse(catalogUnavailable) })
    renderRoute(<CatalogPage />, { path: '/catalogo' })
    expect(await screen.findByRole('heading', { name: 'Catálogo indisponível' })).toBeTruthy()
    expect(screen.queryByText(/nonexistent/)).toBeNull()
    await userEvent.click(screen.getByRole('button', { name: 'Detalhes técnicos' }))
    expect(screen.getByText(/nonexistent/)).toBeTruthy()
  })

  it('catálogo vazio tem estado próprio', async () => {
    stubApi({ catalog: () => jsonResponse({ ...catalogUnavailable, catalog: { ...catalogUnavailable.catalog, state: 'empty', explanation: null }, explanation: null }) })
    renderRoute(<CatalogPage />, { path: '/catalogo' })
    expect(await screen.findByRole('heading', { name: 'Catálogo vazio' })).toBeTruthy()
  })

  it('erro de rede permite tentar de novo', async () => {
    let fail = true
    stubApi({
      catalog: () => {
        if (fail) throw new TypeError('failed')
        return jsonResponse(catalogFixture)
      },
    })
    renderRoute(<CatalogPage />, { path: '/catalogo' })
    expect(await screen.findByText('Não conseguimos falar com o motor do Montaê')).toBeTruthy()
    fail = false
    await userEvent.click(screen.getByRole('button', { name: 'Tentar novamente' }))
    expect(await screen.findByRole('tab', { name: /Todos/ })).toBeTruthy()
  })

  it('adiciona, substitui e remove peças da bancada', async () => {
    stubApi()
    const { store } = renderRoute(<CatalogPage />, { path: '/catalogo', route: '/catalogo?tipo=psu&preco=com' })
    const adds = await screen.findAllByRole('button', { name: /^Adicionar à bancada/ })
    await userEvent.click(adds[0] as HTMLElement)
    const firstId = store.getState().slots.psu
    expect(firstId).toBeTruthy()
    const replace = screen.getAllByRole('button', { name: /^Substituir na bancada/ })
    await userEvent.click(replace[0] as HTMLElement)
    const secondId = store.getState().slots.psu
    expect(secondId).not.toBe(firstId)
    await userEvent.click(screen.getByRole('button', { name: /^Remover da bancada/ }))
    expect(store.getState().slots.psu).toBeUndefined()
  })
})

describe('Detalhe do componente', () => {
  const route = (id: string) => ({ path: '/catalogo/:id', route: `/catalogo/${id}` })

  it('reúne especificações, observações, origem da imagem e ofertas', async () => {
    stubApi()
    renderRoute(<ComponentDetailPage />, route('cpu-intel-xeon-e5-2650-v4'))
    expect(await screen.findByRole('heading', { level: 1, name: /E5-2650 V4/ })).toBeTruthy()
    expect(screen.getByRole('heading', { name: 'Especificações' })).toBeTruthy()
    expect(screen.getByText('105 W')).toBeTruthy()
    expect(screen.getByRole('heading', { name: 'Observações técnicas' })).toBeTruthy()
    expect(screen.getByRole('link', { name: /página de origem/ }).getAttribute('rel')).toBe('noopener noreferrer')
    const store = screen.getByRole('link', { name: /Ver na loja KaBuM!/ })
    const offer = catalogFixture.components.find((component) => component.id === 'cpu-intel-xeon-e5-2650-v4')?.prices[0]
    expect(store.getAttribute('href')).toBe(`/r/${offer?.id}`)
    expect(screen.getByRole('img', { name: /Ilustração da categoria/ }).getAttribute('src')).toContain('fallback-cpu')
    expect(document.title).toContain('E5-2650')
  })

  it('mostra conflito de especificação e ainda permite ir para a bancada', async () => {
    stubApi()
    const { store } = renderRoute(<ComponentDetailPage />, route('mb-machinist-pr9-x99'))
    expect(await screen.findByText('Conflito de especificação registrado')).toBeTruthy()
    await userEvent.click(screen.getByRole('button', { name: /^Adicionar à bancada/ }))
    expect(store.getState().slots.motherboard).toBe('mb-machinist-pr9-x99')
  })

  it('componente sem oferta diz que não tem preço', async () => {
    const [first] = catalogFixture.components
    if (!first) throw new Error('fixture sem componentes')
    const withoutOffer = {
      ...catalogFixture,
      components: catalogFixture.components.map((component) =>
        component.id === first.id ? { ...component, price_cents: null, price_currency: null, price_store: null, price_source: null, price_url: null, price_updated_at: null, price_in_stock: null, price_note: null, price_freshness: null, prices: [] } : component,
      ),
    }
    stubApi({ catalog: () => jsonResponse(withoutOffer) })
    renderRoute(<ComponentDetailPage />, route(first.id))
    expect(await screen.findByText(/Nenhuma oferta deste componente/)).toBeTruthy()
    expect(screen.queryByRole('link', { name: /Ver na loja/ })).toBeNull()
  })

  it('com o catálogo já carregado, o título é o nome do componente', async () => {
    stubApi()
    const first = renderRoute(<ComponentDetailPage />, route('cpu-intel-xeon-e5-2650-v4'))
    await screen.findByRole('heading', { level: 1, name: /E5-2650 V4/ })
    first.unmount()
    document.title = ''
    renderRoute(<ComponentDetailPage />, route('cpu-intel-xeon-e5-2620-v3'))
    await screen.findByRole('heading', { level: 1, name: /E5-2620 v3/ })
    expect(document.title).toContain('E5-2620')
  })

  it('id inexistente tem estado próprio', async () => {
    stubApi()
    renderRoute(<ComponentDetailPage />, route('nao-existe'))
    expect(await screen.findByRole('heading', { name: 'Componente não encontrado' })).toBeTruthy()
    expect(screen.getByRole('link', { name: 'Ver o catálogo' })).toBeTruthy()
  })
})

describe('Montagem por peças', () => {
  it('avisa com o texto exato que o motor não avalia a montagem e não usa selo verde', async () => {
    stubApi()
    renderRoute(<PartsPage />, { path: '/montar/pecas' })
    expect(screen.getByText(MANUAL_NOTICE)).toBeTruthy()
    await screen.findByRole('tab', { name: /Processadores/ })
    expect(screen.queryByText('Compatibilidade confirmada')).toBeNull()
    expect(screen.queryByRole('tab', { name: /Todos/ })).toBeNull()
  })

  it('escolhe uma peça por slot, preserva as demais e permite conflito', async () => {
    stubApi()
    const { store } = renderRoute(<PartsPage />, { path: '/montar/pecas', route: '/montar/pecas?tipo=motherboard' })
    const conflict = await screen.findByRole('button', { name: /Adicionar à bancada: Placa Mãe Machinist PR9/ })
    await userEvent.click(conflict)
    expect(store.getState().slots.motherboard).toBe('mb-machinist-pr9-x99')
    await userEvent.click(screen.getByRole('tab', { name: /Fontes/ }))
    await waitFor(() => expect(location()).toContain('tipo=psu'))
    await userEvent.click(screen.getAllByRole('button', { name: /^Adicionar à bancada/ })[0] as HTMLElement)
    expect(Object.keys(store.getState().slots).sort()).toEqual(['motherboard', 'psu'])
  })

  it('a ponte para o motor envia as peças como requisito', async () => {
    const fetchMock = stubApi({ recommend: () => jsonResponse(recommendFixture) })
    const { store } = renderRoute(<PartsPage />, {
      path: '/montar/pecas',
      build: { slots: { cpu: 'cpu-intel-xeon-e5-2650-v4' } },
      extraRoutes: [{ path: '/montar/orcamento', element: <BudgetPage /> }],
    })
    await userEvent.click(screen.getByRole('button', { name: 'Completar a montagem com o motor' }))
    expect(screen.getByText(/usa todas as peças da bancada como requisito/)).toBeTruthy()
    await userEvent.type(screen.getByLabelText('Quanto você pretende gastar?'), '3000')
    await userEvent.click(screen.getByRole('button', { name: 'Completar montagem' }))
    expect(await screen.findByText('A peça escolhida é obrigatória nesta consulta')).toBeTruthy()
    expect(store.getState().budgetCents).toBe(300_000)
    const call = fetchMock.mock.calls.find(([url]) => String(url).includes('recommend'))
    expect(recommendBody(call)).toEqual({ budget_cents: 300_000, must_use_existing: ['cpu-intel-xeon-e5-2650-v4'] })
  })
})

describe('Início e Como funciona', () => {
  it('início comunica o valor, oferece os dois caminhos e usa contagens reais', async () => {
    stubApi()
    renderRoute(<HomePage />)
    expect(screen.getByRole('heading', { level: 1, name: 'Monte seu PC com inteligência.' })).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Começar com orçamento' })).toBeTruthy()
    expect(screen.getByRole('link', { name: 'Começar com peças' }).getAttribute('href')).toBe('/montar/pecas')
    const cpuCount = catalogFixture.components.filter((component) => component.component_type === 'cpu').length
    const strip = await screen.findByRole('link', { name: /Processadores/ })
    expect(strip.textContent).toContain(String(cpuCount))
    expect(strip.getAttribute('href')).toBe('/catalogo?tipo=cpu')
  })

  it('início leva o orçamento para a página de montagem', async () => {
    stubApi({ recommend: () => jsonResponse(recommendFixture) })
    renderRoute(<HomePage />, { extraRoutes: [{ path: '/montar/orcamento', element: <BudgetPage /> }] })
    await userEvent.type(screen.getByLabelText('Quanto você pretende gastar?'), '3.000')
    await userEvent.click(screen.getByRole('button', { name: 'Começar com orçamento' }))
    expect(await screen.findByRole('heading', { name: 'Montagem por orçamento' })).toBeTruthy()
  })

  it('como funciona usa a janela informada pela API', async () => {
    stubApi()
    renderRoute(<MethodPage />, { path: '/como-funciona' })
    expect(screen.getByRole('heading', { level: 1, name: 'Como o Montaê funciona' })).toBeTruthy()
    expect(screen.getByRole('heading', { name: /psu-v1/ })).toBeTruthy()
    expect(await screen.findByText(new RegExp(`Até ${catalogFixture.catalog.fresh_price_days} dias ele é recente`))).toBeTruthy()
    expect(screen.getByText(new RegExp(`até ${catalogFixture.catalog.max_price_age_days} dias, a configuração ainda pode ser recomendada`))).toBeTruthy()
    expect(screen.getByText(/Preço visto em DD\/MM\/AAAA — confira na loja/)).toBeTruthy()
    expect(screen.getByRole('heading', { name: 'Limitações atuais' })).toBeTruthy()
  })
})

describe('Rotas', () => {
  function renderApp(initial: string) {
    stubApi()
    const router = createMemoryRouter(routes, { initialEntries: [initial] })
    render(
      <BuildProvider store={createBuildStore(INITIAL_SNAPSHOT)}>
        <RouterProvider router={router} />
      </BuildProvider>,
    )
    return router
  }

  it.each([
    ['/montar', '/montar/orcamento', ''],
    ['/montar-orcamento', '/montar/orcamento', ''],
    ['/montar-orcamento?orcamento=300000', '/montar/orcamento', '?orcamento=300000'],
    ['/montar-manual', '/montar/pecas', ''],
    ['/montar-manual?tipo=ram', '/montar/pecas', '?tipo=ram'],
  ])('%s redireciona', async (from, pathname, search) => {
    stubApi({ recommend: () => jsonResponse(recommendFixture) })
    const router = createMemoryRouter(routes, { initialEntries: [from] })
    render(
      <BuildProvider store={createBuildStore(INITIAL_SNAPSHOT)}>
        <RouterProvider router={router} />
      </BuildProvider>,
    )
    await waitFor(() => expect(router.state.location.pathname).toBe(pathname))
    expect(router.state.location.search).toBe(search)
  })

  it('rota desconhecida mostra página própria, com navegação', async () => {
    renderApp('/nao-existe')
    expect(await screen.findByRole('heading', { name: 'Esta página não existe' })).toBeTruthy()
    expect(screen.getByRole('navigation', { name: 'Navegação principal' })).toBeTruthy()
    expect(screen.getByRole('link', { name: 'Pular para o conteúdo' }).getAttribute('href')).toBe('#conteudo')
  })

  it('catálogo tem a bancada ao lado; o início não', async () => {
    renderApp('/catalogo')
    expect(await screen.findByRole('complementary', { name: 'Bancada de montagem' })).toBeTruthy()
    expect(screen.getAllByRole('main')).toHaveLength(1)
  })
})
