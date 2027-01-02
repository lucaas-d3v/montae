import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { RouterProvider, createMemoryRouter } from 'react-router-dom'
import { render } from '@testing-library/react'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import { routes } from '../app/router'
import { BuildProvider } from '../features/build/BuildProvider'
import { createBuildStore } from '../features/build/buildStore'
import { INITIAL_SNAPSHOT } from '../features/build/buildReducer'
import catalogFixture from '../test/fixtures/catalog.json'
import catalogUnavailable from '../test/fixtures/catalog-unavailable.json'
import errorNoConfig from '../test/fixtures/error-no-config-match.json'
import errorValidation from '../test/fixtures/error-validation.json'
import recommendFixture from '../test/fixtures/recommend-500000.json'
import kitFixture from '../test/fixtures/recommend-90000-kit.json'
import reviewFixture from '../test/fixtures/recommend-100000-review-only.json'
import { formatBRL } from '../lib/money'
import { makeCheck } from '../test/factories'
import { jsonResponse, renderRoute, resetStores, stubApi } from '../test/helpers'
import { Component as BudgetPage } from './Budget'
import { Component as CatalogPage } from './Catalog'
import { Component as ComponentDetailPage } from './ComponentDetail'
import { Component as HomePage } from './Home'
import { Component as MethodPage } from './Method'
import { Component as PartsPage } from './Parts'
import { Component as PartsListPage } from './PartsList'
import { Component as PrivacyPage } from './Privacy'
import { Component as ContactPage } from './Contact'
import { Component as AffiliatesPage } from './Affiliates'
import { CONTACT_EMAIL } from '../lib/contact'

beforeEach(() => resetStores())
afterEach(() => vi.unstubAllGlobals())

/** Sem opções em destaque, a lista completa já vem aberta: é ela que estes testes cobrem. */
const listFixture = { ...recommendFixture, picks: [] }
const reviewListFixture = { ...reviewFixture, cheapest_available: null }

function location(): string {
  return screen.getByTestId('location').textContent ?? ''
}

function recommendBody(call: [RequestInfo | URL, RequestInit?] | undefined): unknown {
  return JSON.parse(String(call?.[1]?.body))
}

describe('Peças que servem na bancada', () => {
  const board = catalogFixture.components.find((c) => c.id === 'mb-msi-a520m-a-pro')!
  const problem = { rule: 'cpu_motherboard', status: 'incompatible', reason: 'socket mismatch', code: 'socket_mismatch' }
  const options = () =>
    jsonResponse({
      component_type: 'cpu',
      options: catalogFixture.components
        .filter((c) => c.component_type === 'cpu')
        .map((c) => (c.socket === 'AM4' ? { component_id: c.id, fit: 'confirmed', problems: [] } : { component_id: c.id, fit: 'incompatible', problems: [problem] })),
    })

  it('marca o que serve, põe o resto no fim com o motivo e deixa esconder', async () => {
    const fetchMock = stubApi({ options })
    renderRoute(<PartsPage />, { path: '/montar/pecas', build: { slots: { motherboard: board.id } } })
    expect((await screen.findAllByText('Serve na sua montagem')).length).toBeGreaterThan(0)
    const call = fetchMock.mock.calls.find(([url]) => String(url).includes('/mount/options'))
    expect(recommendBody(call)).toEqual({ component_ids: [board.id], component_type: 'cpu' })
    const rows = screen.getAllByRole('article')
    const firstUnfit = rows.findIndex((row) => within(row).queryByText('Não serve'))
    expect(firstUnfit).toBeGreaterThan(0)
    expect(rows.slice(firstUnfit).every((row) => within(row).queryByText('Não serve'))).toBe(true)
    expect(within(rows[firstUnfit]!).getByText('O socket do processador e o da placa-mãe são diferentes.')).toBeTruthy()

    await userEvent.click(screen.getByRole('button', { name: /^Esconder \d+ que não servem$/ }))
    expect(screen.queryByText('Não serve')).toBeNull()
    expect(location()).toContain('servem=1')
    await userEvent.click(screen.getByRole('button', { name: /^Mostrar \d+ que não servem$/ }))
    expect(screen.getAllByText('Não serve').length).toBeGreaterThan(0)
  })

  it('com a bancada vazia não consulta nem marca nada', async () => {
    const fetchMock = stubApi({ options })
    renderRoute(<PartsPage />, { path: '/montar/pecas' })
    expect((await screen.findAllByRole('article')).length).toBeGreaterThan(0)
    expect(fetchMock.mock.calls.some(([url]) => String(url).includes('/mount/options'))).toBe(false)
    expect(screen.queryByText('Serve na sua montagem')).toBeNull()
  })

  it('se a consulta falha, a lista continua usável', async () => {
    stubApi({ options: () => jsonResponse({}, 500) })
    renderRoute(<PartsPage />, { path: '/montar/pecas', build: { slots: { motherboard: board.id } } })
    expect((await screen.findAllByRole('article')).length).toBeGreaterThan(0)
    expect(screen.queryByText('Não serve')).toBeNull()
  })
})

describe('Montagem por orçamento', () => {
  it('sem orçamento na URL, não consulta o motor', () => {
    const fetchMock = stubApi()
    renderRoute(<BudgetPage />, { path: '/montar/orcamento' })
    expect(screen.getByRole('button', { name: 'Montar meu PC' })).toBeTruthy()
    expect(fetchMock.mock.calls.some(([url]) => String(url).includes('recommend'))).toBe(false)
  })

  it('mostra as opções em destaque, troca pela aba e guarda a escolha na URL', async () => {
    stubApi({ recommend: () => jsonResponse(recommendFixture) })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=500000' })
    const best = recommendFixture.picks[recommendFixture.picks.length - 1]
    const cheapest = recommendFixture.picks[0]
    const sheet = await screen.findByRole('article', { name: 'O melhor PC até R$ 5.000' })
    await waitFor(() => expect(within(sheet).getAllByRole('link', { name: /visto na/ })).toHaveLength(8))
    expect(within(sheet).getByText(formatBRL(best?.config.total_price_cents as number))).toBeTruthy()
    expect(screen.queryByRole('region', { name: /Cabem no orçamento/ })).toBeNull()
    await userEvent.click(screen.getByRole('tab', { name: /Mais em conta/ }))
    const cheap = await screen.findByRole('article', { name: 'O PC mais em conta' })
    expect(within(cheap).getByText(formatBRL(cheapest?.config.total_price_cents as number))).toBeTruthy()
    expect(location()).toContain('opcao=cheapest')
  })

  it('com resultado, as opções do formulário viram uma linha que abre e fecha', async () => {
    stubApi({ recommend: () => jsonResponse(recommendFixture) })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=500000&pagar=pix' })
    const summary = await screen.findByRole('button', { name: /Jogos, Econômico, no PIX/ })
    const form = summary.closest('form') as HTMLElement
    expect(summary.getAttribute('aria-expanded')).toBe('false')
    expect(form.dataset['collapsed']).toBe('true')
    await userEvent.click(summary)
    expect(summary.getAttribute('aria-expanded')).toBe('true')
    expect(form.dataset['collapsed']).toBeUndefined()
  })

  it('avisa a BIOS mínima junto da montagem, e muda o texto se a placa já é da pessoa', async () => {
    const minBios = 'F10'
    const best = recommendFixture.picks[recommendFixture.picks.length - 1]!
    const config = { ...best.config, cpu_support: { ...best.config.cpu_support, min_bios: minBios, bios_unlisted: false } }
    stubApi({ recommend: () => jsonResponse({ ...recommendFixture, picks: [{ ...best, config }] }) })
    const { unmount } = renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=500000&opcao=best' })
    expect(await screen.findByText(`Antes de comprar, pergunte ao vendedor se a placa-mãe já vem com a BIOS ${minBios} ou mais nova. Com uma versão antiga, o PC pode não ligar com este processador.`)).toBeTruthy()
    unmount()

    const owned = { ...config, owned_component_ids: [config.motherboard.id] }
    stubApi({ recommend: () => jsonResponse({ ...recommendFixture, picks: [{ kind: 'cheapest', config: owned }] }) })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: `/montar/orcamento?orcamento=500000&ja_tenho=${config.motherboard.id}` })
    expect(await screen.findByText(/^Confira se a sua placa-mãe tem a BIOS/)).toBeTruthy()
  })

  it('avisa quando o processador não acompanha a placa de vídeo que a pessoa já tem', async () => {
    const best = recommendFixture.picks[recommendFixture.picks.length - 1]!
    const config = { ...best.config, gpu_outpaces_cpu: true, owned_component_ids: [best.config.cpu.id, best.config.gpu!.id] }
    stubApi({ recommend: () => jsonResponse({ ...recommendFixture, picks: [{ ...best, config }] }) })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: `/montar/orcamento?orcamento=500000&ja_tenho=${config.owned_component_ids.join(',')}` })
    expect(await screen.findByText(new RegExp(`o ${best.config.cpu.short_name} não acompanha a sua ${best.config.gpu!.short_name} em jogos`))).toBeTruthy()
  })

  it('o total no PIX soma o valor normal nas peças sem PIX e diz quais são', async () => {
    const best = recommendFixture.picks.find((pick) => pick.kind === 'best')!.config
    // Hoje toda peça desta montagem tem preço no PIX: a loja da fonte deixa de informar.
    const components = catalogFixture.components.map((component) =>
      component.id === best.psu.id ? { ...component, pix_price_cents: null, prices: component.prices.map((price) => ({ ...price, pix_price_cents: null })) } : component,
    )
    stubApi({ recommend: () => jsonResponse(recommendFixture), catalog: () => jsonResponse({ ...catalogFixture, components }) })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=500000&opcao=best' })
    const sheet = await screen.findByRole('article', { name: 'O melhor PC até R$ 5.000' })
    const parts = [best.cpu, best.motherboard, ...best.ram, ...best.storage, best.gpu, best.cooler, best.case, best.psu].flatMap((part) => components.filter((c) => c.id === part?.id))
    const pix = parts.reduce((sum, part) => sum + (part.pix_price_cents ?? part.price_cents ?? 0), 0)
    expect(parts.filter((part) => part.pix_price_cents === null).map((part) => part.component_type)).toEqual(['psu'])
    expect(await within(sheet).findByText(formatBRL(pix))).toBeTruthy()
    expect(within(sheet).getByText(/a loja não informa outro: fonte\./)).toBeTruthy()
  })

  it('o cooler que vem na caixa aparece na folha sem preço nem link', async () => {
    stubApi({ recommend: () => jsonResponse(recommendFixture) })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=500000&opcao=cheapest' })
    const sheet = await screen.findByRole('article', { name: 'O PC mais em conta' })
    const row = within(sheet).getByText('AMD Wraith Stealth').closest('li') as HTMLElement
    expect(within(row).getByText('Vem na caixa')).toBeTruthy()
    expect(within(row).queryByRole('link')).toBeNull()
    expect(await within(sheet).findByText(formatBRL(recommendFixture.picks.find((pick) => pick.kind === 'cheapest')!.config.total_price_cents))).toBeTruthy()
  })

  it('o PC mais barato que não serve de opção fica em uma linha, com o risco antes do preço e o link', async () => {
    const config = kitFixture.picks[0]!.config
    stubApi({ recommend: () => jsonResponse({ ...recommendFixture, cheapest_within_budget: config }) })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=500000&modo=seguro' })
    const link = await screen.findByRole('link', { name: 'Ver o PC mais barato' })
    const text = link.closest('p')!.textContent!
    expect(text).toContain(config.kit!.risk_summary)
    expect(text.indexOf(config.kit!.risk_summary!)).toBeLessThan(text.indexOf(formatBRL(config.total_price_cents)))
    const href = new URL(link.getAttribute('href')!, 'https://exemplo.test')
    expect(href.pathname).toBe('/montar/lista')
    expect(href.searchParams.get('pecas')).toBe(config.id.replaceAll('|', ','))
    expect(href.searchParams.get('modo')).toBe('seguro')
  })

  it('sem PC mais barato à parte, inclusive em resposta antiga da API, a linha não aparece', async () => {
    const { cheapest_within_budget: _, ...old } = recommendFixture
    stubApi({ recommend: () => jsonResponse(old) })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=500000' })
    await screen.findByRole('article', { name: 'O melhor PC até R$ 5.000' })
    expect(screen.queryByRole('link', { name: 'Ver o PC mais barato' })).toBeNull()
  })

  it('a aba diz que o PC tem risco antes do preço, e só a dele', async () => {
    const risky = { ...kitFixture.picks[0]!, kind: 'cheapest' }
    const best = recommendFixture.picks.at(-1)!
    stubApi({ recommend: () => jsonResponse({ ...recommendFixture, picks: [risky, best] }) })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=500000' })
    expect(await screen.findByRole('tab', { name: /^Mais em conta\s*Tem risco\s*R\$.*Sem placa de vídeo$/ })).toBeTruthy()
    expect(screen.getByRole('tab', { name: /^Melhor/ }).textContent).not.toContain('Tem risco')
  })

  it('as abas dizem quanto cada opção custa a mais que a mais em conta', async () => {
    stubApi({ recommend: () => jsonResponse(recommendFixture) })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=500000' })
    const tabs = await screen.findAllByRole('tab')
    expect(tabs[0]!.textContent).not.toMatch(/\+R\$/)
    const [first, , last] = recommendFixture.picks
    const diff = Math.round((last!.config.total_price_cents - first!.config.total_price_cents) / 100) * 100
    expect(tabs.at(-1)!.textContent).toContain(`+R$ ${(diff / 100).toLocaleString('pt-BR')}`)
  })

  it('quando todas as opções têm kit com risco, o PC sem risco aparece antes das abas', async () => {
    const risky = kitFixture.picks[0]!
    stubApi({ recommend: () => jsonResponse({ ...recommendFixture, picks: [risky], next_upgrade: null, pix_upgrade: null }) })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=90000' })
    const link = await screen.findByRole('link', { name: 'Ver o PC sem risco' })
    expect(link.closest('p')!.textContent).toContain(formatBRL(risky.without_risk!.total_price_cents))
    const sheet = screen.getAllByRole('article')[0]!
    expect(Boolean(link.compareDocumentPosition(sheet) & Node.DOCUMENT_POSITION_FOLLOWING)).toBe(true)
  })

  it('para jogos, o PC sem placa de vídeo avisa o que ele não roda; para trabalho, não', async () => {
    const risky = { ...kitFixture.picks[0]!, kind: 'best' }
    stubApi({ recommend: () => jsonResponse({ ...recommendFixture, picks: [risky] }) })
    const { unmount } = renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=500000' })
    expect(await screen.findByText(/^Este PC não tem placa de vídeo/)).toBeTruthy()
    unmount()
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=500000&uso=trabalho' })
    await screen.findByRole('article', { name: 'O melhor PC até R$ 5.000' })
    expect(screen.queryByText(/^Este PC não tem placa de vídeo/)).toBeNull()
  })

  it('o próximo passo e o valor mínimo citam o risco do kit antes do total', async () => {
    const config = kitFixture.picks[0]!.config
    const summary = config.kit!.risk_summary!
    stubApi({ recommend: () => jsonResponse({ ...recommendFixture, pix_upgrade: null, next_upgrade: { ...recommendFixture.next_upgrade, config } }) })
    const { unmount } = renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=500000' })
    const step = await screen.findByText(/O PC completo sairia por/)
    expect(step.textContent!.indexOf(summary)).toBeGreaterThanOrEqual(0)
    expect(step.textContent!.indexOf(summary)).toBeLessThan(step.textContent!.indexOf('R$'))
    unmount()

    stubApi({ recommend: () => jsonResponse({ ...reviewFixture, cheapest_available: config }) })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=70000' })
    const hint = await screen.findByText(/O PC completo custa/)
    expect(hint.textContent!.indexOf(summary)).toBeGreaterThanOrEqual(0)
    expect(hint.textContent!.indexOf(summary)).toBeLessThan(hint.textContent!.indexOf('R$'))
  })

  it('avisa que o mesmo valor compra mais no PIX, diz o que piora e troca a forma de pagar', async () => {
    const fetchMock = stubApi({ recommend: () => jsonResponse(recommendFixture) })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=500000&opcao=best' })
    const { config } = recommendFixture.pix_upgrade
    expect(await screen.findByRole('heading', { name: `No PIX, os mesmos R$ 5.000 levam ${config.gpu.short_name}` })).toBeTruthy()
    expect(screen.getByText(`O PC completo sai por ${formatBRL(config.total_price_cents)} no PIX. Em troca, o SSD fica com ${config.storage[0]!.specs.capacity_gb} GB.`)).toBeTruthy()
    // Sem gasto a mais, o aviso do PIX vem no lugar do próximo passo.
    expect(screen.queryByRole('heading', { name: /^Com mais/ })).toBeNull()
    await userEvent.click(screen.getByRole('button', { name: 'Ver no PIX' }))
    await waitFor(() => expect(recommendBody(fetchMock.mock.calls.filter(([url]) => String(url).includes('recommend')).at(-1))).toEqual({ budget_cents: 500_000, pay_with_pix: true }))
    expect(location()).toBe('/montar/orcamento?orcamento=500000&pagar=pix')
  })

  it('quando só cabe no PIX, diz isso com o risco do kit antes do total', async () => {
    const config = kitFixture.picks[0]!.config
    stubApi({ recommend: () => jsonResponse({ ...reviewFixture, pix_upgrade: { config, improved: [], reduced: [] } }) })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=90000' })
    expect(await screen.findByRole('heading', { name: 'No PIX, R$ 900 já bastam' })).toBeTruthy()
    const text = screen.getByText(/no PIX\.$/).textContent!
    expect(text.indexOf(config.kit!.risk_summary!)).toBeGreaterThanOrEqual(0)
    expect(text.indexOf(config.kit!.risk_summary!)).toBeLessThan(text.indexOf('R$'))
  })

  it('sugere o próximo passo acima do valor e leva a ele', async () => {
    const fetchMock = stubApi({ recommend: () => jsonResponse({ ...recommendFixture, pix_upgrade: null }) })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=500000&opcao=best' })
    const upgrade = recommendFixture.next_upgrade
    expect(await screen.findByRole('heading', { name: `Com mais ${formatBRL(upgrade.over_budget_cents)}, dá para levar ${upgrade.config.gpu.short_name}` })).toBeTruthy()
    // O botão arredonda para cima, em reais inteiros.
    const reais = Math.ceil(upgrade.config.total_price_cents / 100)
    await userEvent.click(screen.getByRole('button', { name: `Ver com R$ ${reais.toLocaleString('pt-BR')}` }))
    await waitFor(() => expect(recommendBody(fetchMock.mock.calls.filter(([url]) => String(url).includes('recommend')).at(-1))).toEqual({ budget_cents: reais * 100 }))
    expect(location()).toBe(`/montar/orcamento?orcamento=${reais * 100}&de=500000`)
    // Um salto só: o valor original fica na tela, com volta, e não aparece outro próximo passo.
    expect(await screen.findByRole('button', { name: 'Voltar para R$ 5.000' })).toBeTruthy()
    expect(screen.queryByRole('heading', { name: /^Com mais / })).toBeNull()
    await userEvent.click(screen.getByRole('button', { name: 'Voltar para R$ 5.000' }))
    await waitFor(() => expect(location()).toBe('/montar/orcamento?orcamento=500000'))
  })

  it.each(['abc', '-5', '0', '99999999999999'])('link com orçamento "%s" explica o problema e não consulta o motor', async (value) => {
    const fetchMock = stubApi()
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: `/montar/orcamento?orcamento=${value}`, build: { slots: {}, budgetCents: 300_000 } })
    expect(await screen.findByText('O valor que veio no link não é válido. Digite quanto você quer gastar.')).toBeTruthy()
    expect((screen.getByLabelText('Quanto você pretende gastar?') as HTMLInputElement).value).toBe('')
    expect(fetchMock.mock.calls.some(([url]) => String(url).includes('recommend'))).toBe(false)
  })

  it.each([
    ['0', 'Digite um valor maior que zero.'],
    ['999.999.999.999', 'Confira os zeros: o limite aqui é R$ 1.000.000.'],
  ])('recusa %s no campo', async (typed, message) => {
    stubApi()
    renderRoute(<BudgetPage />, { path: '/montar/orcamento' })
    await userEvent.type(screen.getByLabelText('Quanto você pretende gastar?'), typed)
    await userEvent.click(screen.getByRole('button', { name: 'Montar meu PC' }))
    expect(screen.getByText(message)).toBeTruthy()
  })

  it('quando sobra dinheiro e nada compensa, diz para guardar', async () => {
    stubApi({ recommend: () => jsonResponse({ ...recommendFixture, pix_upgrade: null, next_upgrade: null }) })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=600000' })
    expect(await screen.findByText(/^Sobram/, { selector: 'p:not([class*="left"])' })).toBeTruthy()
    expect(screen.getByText(/dá para guardar a diferença/)).toBeTruthy()
  })

  it('sem próximo passo, não sugere gastar mais', async () => {
    stubApi({ recommend: () => jsonResponse({ ...recommendFixture, pix_upgrade: null, next_upgrade: null }) })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=500000' })
    await screen.findByRole('article', { name: 'O melhor PC até R$ 5.000' })
    expect(screen.queryByRole('heading', { name: /^Com mais/ })).toBeNull()
  })

  it('valor baixo demais: diz quanto falta e mostra o PC mais barato', async () => {
    stubApi({ recommend: () => jsonResponse(reviewFixture) })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=100000' })
    expect(await screen.findByRole('heading', { name: 'Com R$ 1.000 ainda não dá' })).toBeTruthy()
    const missing = (reviewFixture.cheapest_available.total_price_cents as number) - 100_000
    expect(screen.getByText(new RegExp(`Faltam ${formatBRL(missing).replace('$', '\\$')}`))).toBeTruthy()
    expect(screen.getByRole('article', { name: 'O PC mais barato' })).toBeTruthy()
  })

  it('"Editar na bancada" leva a montagem para a bancada', async () => {
    stubApi({ recommend: () => jsonResponse(recommendFixture) })
    const { store } = renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=500000', extraRoutes: [{ path: '/montar/pecas', element: <PartsPage /> }] })
    await userEvent.click(await screen.findByRole('button', { name: 'Editar na bancada' }))
    expect(await screen.findByRole('heading', { name: 'Montar por peças' })).toBeTruthy()
    expect(store.getState().slots.gpu).toBe(recommendFixture.picks[recommendFixture.picks.length - 1]?.config.gpu?.id)
  })

  it('converte para centavos, envia só o necessário e guarda na URL e na bancada', async () => {
    const fetchMock = stubApi({ recommend: () => jsonResponse(listFixture) })
    const { store } = renderRoute(<BudgetPage />, { path: '/montar/orcamento' })
    await userEvent.type(screen.getByLabelText('Quanto você pretende gastar?'), '3.000,00')
    await userEvent.click(screen.getByRole('button', { name: 'Montar meu PC' }))
    await screen.findByRole('heading', { name: /Cabem no orçamento/ })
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
    await userEvent.click(screen.getByRole('button', { name: 'Montar meu PC' }))
    expect(screen.getByRole('alert').textContent).toContain('Informe um valor em reais')
    expect(input.getAttribute('aria-invalid')).toBe('true')
    expect(document.activeElement).toBe(input)
    expect(fetchMock.mock.calls.some(([url]) => String(url).includes('recommend'))).toBe(false)
  })

  it('atalho de orçamento consulta direto', async () => {
    const fetchMock = stubApi({ recommend: () => jsonResponse(listFixture) })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento' })
    await userEvent.click(screen.getByRole('button', { name: 'R$ 3.000' }))
    await screen.findByRole('heading', { name: /Cabem no orçamento/ })
    expect(recommendBody(fetchMock.mock.calls.find(([url]) => String(url).includes('recommend')))).toEqual({ budget_cents: 300_000 })
  })

  it('enquanto monta, o botão fica ocupado sem perder o foco e não envia de novo', async () => {
    const fetchMock = stubApi({ recommend: () => new Promise<Response>(() => {}) })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento' })
    await userEvent.type(screen.getByLabelText('Quanto você pretende gastar?'), '2000')
    const submit = screen.getByRole('button', { name: 'Montar meu PC' })
    await userEvent.click(submit)
    await waitFor(() => expect(submit.getAttribute('aria-disabled')).toBe('true'))
    expect(submit.textContent).toBe('Montando…')
    expect(submit.hasAttribute('disabled')).toBe(false)
    expect(document.activeElement).toBe(submit)
    const sent = () => fetchMock.mock.calls.filter(([url]) => String(url).includes('recommend')).length
    const before = sent()
    await userEvent.click(submit)
    expect(sent()).toBe(before)
  })

  it('separa recomendadas de revisão, sem contagens gigantes', async () => {
    stubApi({ recommend: () => jsonResponse(listFixture) })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=300000' })
    const recommended = await screen.findByRole('region', { name: /Cabem no orçamento/ })
    expect(within(recommended).getAllByRole('article')).toHaveLength(recommendFixture.configs.length)
    // Sem contagem gigante no título: o número de montagens não ajuda a escolher.
    expect(within(recommended).queryByText(recommendFixture.configs_pagination.total.toLocaleString('pt-BR'))).toBeNull()
    const review = screen.getByRole('region', { name: /Com ressalva/ })
    expect(within(review).queryByRole('article')).toBeNull()
    await userEvent.click(within(review).getByRole('button', { name: 'Mostrar com ressalva' }))
    expect(within(review).getAllByRole('article')).toHaveLength(recommendFixture.review_candidates.length)
    expect(within(review).getAllByText('Com ressalva').length).toBeGreaterThan(0)
  })

  it('sem recomendações: mostra a explicação da API, abre a revisão e sugere valor vindo do backend', async () => {
    const fetchMock = stubApi({ recommend: () => jsonResponse(reviewListFixture) })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=100000' })
    expect(await screen.findByText('Nenhuma montagem para este valor')).toBeTruthy()
    await userEvent.click(screen.getByRole('button', { name: 'Detalhes técnicos' }))
    expect(screen.getByText(String(reviewFixture.explanation))).toBeTruthy()
    const review = screen.getByRole('region', { name: /Com ressalva/ })
    expect(within(review).getAllByRole('article').length).toBeGreaterThan(0)
    const over = reviewFixture.review_candidates.find((candidate) => candidate.financial_status === 'over_budget')
    const suggestion = await screen.findByRole('button', { name: /^Montar com R\$/ })
    expect(over?.total_price_cents).toBeTruthy()
    const cents = over?.total_price_cents as number
    expect(suggestion.textContent).toContain(formatBRL(cents))
    await userEvent.click(suggestion)
    await waitFor(() => expect(location()).toBe(`/montar/orcamento?orcamento=${cents}`))
    await waitFor(() => expect(fetchMock.mock.calls.filter(([url]) => String(url).includes('recommend')).length).toBeGreaterThanOrEqual(2))
  })

  it('NO_CONFIG_MATCH lê message e details do contrato e leva ao catálogo', async () => {
    stubApi({ recommend: () => jsonResponse(errorNoConfig, 422) })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=300000' })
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
        return jsonResponse(listFixture)
      },
    })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=300000' })
    expect(await screen.findByText('Não conseguimos falar com o servidor do Montaê')).toBeTruthy()
    online = true
    await userEvent.click(screen.getByRole('button', { name: 'Tentar novamente' }))
    expect(await screen.findByRole('heading', { name: /Cabem no orçamento/ })).toBeTruthy()
  })

  it('resposta fora do contrato vira erro controlado, sem quebrar a página', async () => {
    stubApi({ recommend: () => jsonResponse({ configs: 'nada' }) })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=300000' })
    expect(await screen.findByText('O servidor respondeu de forma inesperada')).toBeTruthy()
    expect(screen.getByRole('heading', { name: 'Seu PC pelo valor que você tem' })).toBeTruthy()
  })

  it('a paginação e a configuração expandida ficam na URL', async () => {
    const fetchMock = stubApi({ recommend: () => jsonResponse(listFixture) })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=300000' })
    const recommended = await screen.findByRole('region', { name: /Cabem no orçamento/ })
    await userEvent.click(within(recommended).getAllByRole('button', { name: 'Por que essas peças?' })[0] as HTMLElement)
    expect(location()).toContain(`config=${encodeURIComponent(recommendFixture.configs[0]?.id ?? '')}`)
    await userEvent.click(within(recommended).getByRole('button', { name: 'Próxima' }))
    await waitFor(() => expect(location()).toContain('config_page=2'))
    await waitFor(() => expect(fetchMock.mock.calls.some(([url]) => String(url).includes('config_page=2'))).toBe(true))
  })

  it('abre direto a configuração indicada no link', async () => {
    stubApi({ recommend: () => jsonResponse(listFixture) })
    const id = recommendFixture.configs[1]?.id ?? ''
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: `/montar/orcamento?orcamento=300000&config=${encodeURIComponent(id)}` })
    const card = await screen.findByRole('article', { name: 'Opção 2' })
    expect(within(card).getByRole('button', { name: 'Por que essas peças?' }).getAttribute('aria-expanded')).toBe('true')
    expect(within(card).getByText('Verificações de compatibilidade')).toBeTruthy()
  })

  it('leva a configuração para a bancada e compara até duas', async () => {
    stubApi({ recommend: () => jsonResponse(listFixture) })
    const { store } = renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=300000' })
    await userEvent.click(await screen.findByRole('button', { name: /^Levar para a bancada: Opção 1$/ }))
    const first = recommendFixture.configs[0]
    expect(store.getState().slots.cpu).toBe(first?.cpu.id)
    expect(store.getState().origin).toEqual({ type: 'config', configId: first?.id, budgetCents: 300_000 })

    await userEvent.click(screen.getByRole('button', { name: 'Comparar: Opção 1' }))
    await userEvent.click(screen.getByRole('button', { name: 'Comparar: Opção 2' }))
    expect(screen.getByRole('region', { name: 'Comparação de configurações' })).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Comparar: Opção 3' })).toHaveProperty('disabled', true)
    expect(screen.getByText('Duas configurações lado a lado')).toBeTruthy()
  })

  it('com peças manuais na bancada sem fixar na URL, oferece usá-las como requisito', async () => {
    const first = recommendFixture.configs[0]
    stubApi({ recommend: () => jsonResponse(listFixture) })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=500000', build: { slots: { cpu: first?.cpu.id ?? '' } } })
    expect(await screen.findByText('Sua bancada tem peças escolhidas manualmente')).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Usar as peças da bancada' })).toBeTruthy()
    expect((await screen.findAllByText('1 de 1 peça da bancada coincide')).length).toBeGreaterThan(0)
  })

  it('envia pecas da URL como must_use_existing e permite limpar o filtro', async () => {
    const first = recommendFixture.configs[0]
    const cpuId = first?.cpu.id ?? ''
    const fetchMock = stubApi({ recommend: () => jsonResponse(listFixture) })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: `/montar/orcamento?orcamento=500000&pecas=${cpuId}` })
    expect(await screen.findByText('Completando com 1 peça escolhida')).toBeTruthy()
    const call = fetchMock.mock.calls.find(([url]) => String(url).includes('recommend'))
    expect(recommendBody(call)).toEqual({ budget_cents: 500_000, must_use_existing: [cpuId] })
    await userEvent.click(screen.getByRole('button', { name: 'Montar sem as peças' }))
    await waitFor(() => expect(location()).toBe('/montar/orcamento?orcamento=500000'))
  })

  it('tirar as peças escolhidas não tira as que a pessoa já tem', async () => {
    const first = recommendFixture.configs[0]
    const cpuId = first?.cpu.id ?? ''
    const storageId = first?.storage[0]?.id ?? ''
    stubApi({ recommend: () => jsonResponse(listFixture) })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: `/montar/orcamento?orcamento=500000&pecas=${cpuId}&ja_tenho=${storageId}` })
    await userEvent.click(await screen.findByRole('button', { name: 'Montar sem as peças' }))
    await waitFor(() => expect(location()).toBe(`/montar/orcamento?orcamento=500000&ja_tenho=${storageId}`))
  })

  it('com peça já tenho, o mínimo é o que falta comprar, não o preço do PC completo', async () => {
    const cheapest = { ...reviewFixture.cheapest_available, owned_component_ids: [reviewFixture.cheapest_available.psu.id] }
    stubApi({ recommend: () => jsonResponse({ ...reviewFixture, cheapest_available: cheapest }) })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: `/montar/orcamento?orcamento=100000&ja_tenho=${cheapest.psu.id}` })
    expect(await screen.findByText(/Com o que você já tem, completar o PC custa pelo menos/)).toBeTruthy()
    expect(screen.queryByText(/PC completo mais barato/)).toBeNull()
  })

  it('envia ja_tenho da URL como owned_component_ids e permite desligar a marcação', async () => {
    const first = recommendFixture.configs[0]
    const storageId = first?.storage[0]?.id ?? ''
    const fetchMock = stubApi({ recommend: () => jsonResponse(listFixture) })
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: `/montar/orcamento?orcamento=500000&ja_tenho=${storageId}` })
    expect(await screen.findByText('Com 1 peça que você já tem')).toBeTruthy()
    expect(screen.getByText(/o orçamento vale só para o que falta comprar/)).toBeTruthy()
    const call = fetchMock.mock.calls.find(([url]) => String(url).includes('recommend'))
    expect(recommendBody(call)).toEqual({ budget_cents: 500_000, owned_component_ids: [storageId] })
    await userEvent.click(screen.getByRole('button', { name: 'Comprar todas as peças' }))
    await waitFor(() => expect(location()).toBe('/montar/orcamento?orcamento=500000'))
  })
})

describe('Catálogo', () => {
  it('não usa a contagem fixa: tudo vem da API', async () => {
    stubApi()
    renderRoute(<CatalogPage />, { path: '/catalogo' })
    const tab = await screen.findByRole('tab', { name: /Todos/ })
    expect(tab.textContent).toContain(String(catalogFixture.components.length))
    expect(screen.getByText(/peças encontradas/).textContent).toContain(String(catalogFixture.components.length))
  })

  it('abre pelos processadores que dá para usar, e o Xeon sem placa confirmada vem depois, com aviso ligado ao botão', async () => {
    stubApi()
    renderRoute(<CatalogPage />, { path: '/catalogo', route: '/catalogo?tipo=cpu' })
    await screen.findByRole('tab', { name: /Processadores/ })
    const cards = screen.getAllByRole('article')
    expect(within(cards[0] as HTMLElement).getAllByRole('link')[0]?.textContent).toBe('Ryzen 3 3200G')
    expect(cards.map((card) => card.textContent?.includes('Sem PC confirmado')).indexOf(true)).toBe(cards.length - 1)
    expect(screen.getByRole('status').textContent).toBe('9 peças encontradas, 5 entram num PC conferido')
    const describedText = (name: RegExp) => {
      const id = screen.getByRole('button', { name }).getAttribute('aria-describedby')
      return id === null ? null : document.getElementById(id)?.textContent
    }
    expect(describedText(/Adicionar à bancada: Xeon E5-2650 v4/)).toContain('Ainda não confirmamos nenhum PC que funcione com esta peça')
    expect(describedText(/Adicionar à bancada: Ryzen 3 3200G/)).toBeNull()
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
    expect(screen.getByRole('link', { name: /E5-2650 v4$/ })).toBeTruthy()
    expect(screen.queryByRole('link', { name: /E3-1220 v2/ })).toBeNull()

    await userEvent.clear(search)
    await userEvent.selectOptions(screen.getByLabelText('Preço'), 'com')
    await waitFor(() => expect(location()).toContain('preco=com'))
    await userEvent.selectOptions(screen.getByLabelText('Ordenar por'), 'preco_asc')
    await waitFor(() => expect(location()).toContain('ordem=preco_asc'))
    const prices = screen.getAllByRole('article').map((article) => within(article).getByText(/^R\$ [\d.,]+$/).textContent)
    const cpuPrices = catalogFixture.components.filter((component) => component.component_type === 'cpu' && component.price_cents !== null).map((component) => component.price_cents as number)
    expect(prices).toHaveLength(cpuPrices.length)
    expect(prices[0]).toBe(formatBRL(Math.min(...cpuPrices)))

    await userEvent.click(screen.getAllByRole('button', { name: 'Limpar filtros' })[0] as HTMLElement)
    await waitFor(() => expect(location()).not.toContain('preco='))
    expect(location()).toContain('tipo=cpu')
  })

  it('mostra 12 peças e revela mais 12 por vez, com a quantidade na URL e o foco na primeira nova', async () => {
    stubApi()
    renderRoute(<CatalogPage />, { path: '/catalogo' })
    await screen.findByRole('tab', { name: /Todos/ })
    const total = catalogFixture.components.length
    expect(total).toBeGreaterThan(24)
    expect(screen.getAllByRole('article')).toHaveLength(12)
    expect(screen.getByText(`Mostrando 12 de ${total}`)).toBeTruthy()

    await userEvent.click(screen.getByRole('button', { name: 'Mostrar mais' }))
    expect(screen.getAllByRole('article')).toHaveLength(24)
    expect(location()).toBe('/catalogo?mostrar=24')
    expect(document.activeElement).toBe(within(screen.getAllByRole('article')[12] as HTMLElement).getAllByRole('link')[0])

    for (let shown = 24; shown < total; shown += 12) await userEvent.click(screen.getByRole('button', { name: 'Mostrar mais' }))
    expect(screen.getAllByRole('article')).toHaveLength(total)
    expect(screen.queryByRole('button', { name: 'Mostrar mais' })).toBeNull()
  })

  it('buscar, filtrar, ordenar ou trocar de aba volta às 12 primeiras e mantém o resto da URL', async () => {
    stubApi()
    renderRoute(<CatalogPage />, { path: '/catalogo', route: '/catalogo?preco=com&mostrar=24' })
    await screen.findByRole('tab', { name: /Todos/ })
    expect(screen.getAllByRole('article')).toHaveLength(24)
    await userEvent.selectOptions(screen.getByLabelText('Ordenar por'), 'preco_asc')
    await waitFor(() => expect(location()).toBe('/catalogo?preco=com&ordem=preco_asc'))
    expect(screen.getAllByRole('article')).toHaveLength(12)
  })

  it.each(['abc', '0', '5'])('mostrar=%s na URL vale 12', async (value) => {
    stubApi()
    renderRoute(<CatalogPage />, { path: '/catalogo', route: `/catalogo?mostrar=${value}` })
    await screen.findByRole('tab', { name: /Todos/ })
    expect(screen.getAllByRole('article')).toHaveLength(12)
  })

  it('a busca acha peça que estava além das 12 primeiras', async () => {
    stubApi()
    renderRoute(<CatalogPage />, { path: '/catalogo' })
    const last = catalogFixture.components[catalogFixture.components.length - 1]
    if (!last) throw new Error('fixture vazia')
    await userEvent.type(await screen.findByLabelText('Buscar'), last.id)
    await waitFor(() => expect(screen.getAllByRole('link').map((link) => link.getAttribute('href'))).toContain(`/catalogo/${last.id}`))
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
    expect(await screen.findByText('Não conseguimos falar com o servidor do Montaê')).toBeTruthy()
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
  it('diz o cooler da caixa e as placas-mãe confirmadas, da mais barata para a mais cara', async () => {
    const boards = catalogFixture.components.filter((c) => c.component_type === 'motherboard')
    const am4 = boards.filter((c) => c.socket === 'AM4')
    stubApi({
      options: (_url, init) => {
        expect(JSON.parse(String(init?.body))).toEqual({ component_ids: ['cpu-amd-ryzen-3-3200g'], component_type: 'motherboard' })
        return jsonResponse({ component_type: 'motherboard', options: boards.map((c) => ({ component_id: c.id, fit: c.socket === 'AM4' ? 'confirmed' : 'incompatible', problems: [] })) })
      },
    })
    renderRoute(<ComponentDetailPage />, { path: '/catalogo/:id', route: '/catalogo/cpu-amd-ryzen-3-3200g' })
    const section = await screen.findByRole('region', { name: 'Placas-mãe que servem' })
    const names = within(section).getAllByRole('link').map((link) => link.textContent)
    expect(names).toEqual([...am4].sort((a, b) => (a.price_cents ?? 0) - (b.price_cents ?? 0)).map((c) => c.short_name))
    expect(screen.getByText(/O cooler AMD Wraith Stealth vem na caixa/)).toBeTruthy()
    expect(screen.getByRole('link', { name: 'Montar um PC com esta peça' }).getAttribute('href')).toBe('/montar/orcamento?pecas=cpu-amd-ryzen-3-3200g')
  })

  it('sem par confirmado, diz isso em vez de sumir', async () => {
    stubApi({ options: () => jsonResponse({ component_type: 'motherboard', options: [] }) })
    renderRoute(<ComponentDetailPage />, { path: '/catalogo/:id', route: '/catalogo/cpu-intel-xeon-e5-2650-v4' })
    expect(await screen.findByText(/Nenhuma placa-mãe do catálogo tem suporte confirmado/)).toBeTruthy()
    // O aviso vem antes do botão, e não há atalho para uma montagem que não existe.
    const warning = screen.getByText(/Ainda não confirmamos nenhum PC que funcione com esta peça/)
    const add = screen.getByRole('button', { name: /^Adicionar à bancada/ })
    expect(warning.compareDocumentPosition(add) & Node.DOCUMENT_POSITION_FOLLOWING).toBeTruthy()
    expect(screen.queryByRole('link', { name: 'Montar um PC com esta peça' })).toBeNull()
  })

  const route = (id: string) => ({ path: '/catalogo/:id', route: `/catalogo/${id}` })

  it('reúne especificações, observações, aviso da ilustração e ofertas', async () => {
    stubApi()
    renderRoute(<ComponentDetailPage />, route('cpu-intel-xeon-e5-2650-v4'))
    expect(await screen.findByRole('heading', { level: 1, name: /E5-2650 v4/ })).toBeTruthy()
    expect(screen.getByRole('heading', { name: 'Especificações' })).toBeTruthy()
    expect(screen.getByText('105 W')).toBeTruthy()
    expect(screen.getByRole('heading', { name: 'Observações técnicas' })).toBeTruthy()
    const store = screen.getByRole('link', { name: /Ver na loja KaBuM!/ })
    const offer = catalogFixture.components.find((component) => component.id === 'cpu-intel-xeon-e5-2650-v4')?.prices[0]
    expect(store.getAttribute('href')).toBe(`/r/${offer?.id}`)
    expect(store.getAttribute('rel')).toBe('sponsored noopener')
    expect(screen.getByRole('img', { name: /Desenho genérico: processador/ }).getAttribute('src')).toContain('/cpu.svg')
    expect(document.title).toContain('E5-2650')
  })

  it('mostra conflito de especificação e ainda permite ir para a bancada', async () => {
    stubApi()
    const { store } = renderRoute(<ComponentDetailPage />, route('mb-machinist-pr9-x99'))
    expect(await screen.findByText('A loja publica dados que se contradizem')).toBeTruthy()
    await userEvent.click(screen.getByRole('button', { name: /^Adicionar à bancada/ }))
    expect(store.getState().slots.motherboard).toBe('mb-machinist-pr9-x99')
  })

  it('componente sem oferta diz que não tem preço', async () => {
    const first = catalogFixture.components.find((component) => component.component_type === 'cpu')
    const components = catalogFixture.components.map((component) =>
      component.id === first?.id ? { ...component, price_cents: null, price_currency: null, price_store: null, price_source: null, price_url: null, price_updated_at: null, price_in_stock: null, price_note: null, price_origin: null, prices: [] } : component,
    )
    stubApi({ catalog: () => jsonResponse({ ...catalogFixture, components }) })
    renderRoute(<ComponentDetailPage />, route(first?.id ?? 'sem-preco'))
    expect(await screen.findByText(/Nenhuma oferta deste componente/)).toBeTruthy()
    expect(screen.queryByRole('link', { name: /Ver na loja/ })).toBeNull()
  })

  it('com o catálogo já carregado, o título é o nome do componente', async () => {
    stubApi()
    const first = renderRoute(<ComponentDetailPage />, route('cpu-intel-xeon-e5-2650-v4'))
    await screen.findByRole('heading', { level: 1, name: /E5-2650 v4/ })
    first.unmount()
    document.title = ''
    renderRoute(<ComponentDetailPage />, route('cpu-amd-ryzen-3-3200g'))
    await screen.findByRole('heading', { level: 1, name: /Ryzen 3 3200G/ })
    expect(document.title).toContain('Ryzen 3 3200G')
  })

  it('id inexistente tem estado próprio', async () => {
    stubApi()
    renderRoute(<ComponentDetailPage />, route('nao-existe'))
    expect(await screen.findByRole('heading', { name: 'Componente não encontrado' })).toBeTruthy()
    expect(screen.getByRole('link', { name: 'Ver o catálogo' })).toBeTruthy()
    expect(screen.getByRole('link', { name: 'Montar pelo meu valor' }).getAttribute('href')).toBe('/montar/orcamento')
    expect(document.title).toBe('Peça não encontrada · Montaê')
  })
})

describe('Montagem por peças', () => {
  it('explica que o motor verifica as peças e não usa selo verde antes da hora', async () => {
    stubApi()
    renderRoute(<PartsPage />, { path: '/montar/pecas' })
    expect(screen.getByText(/A lista mostra quais servem/)).toBeTruthy()
    await screen.findByRole('tab', { name: /Processadores/ })
    expect(screen.queryByText('Compatibilidade confirmada')).toBeNull()
    expect(screen.queryByRole('tab', { name: /Todos/ })).toBeNull()
  })

  it('escolhe uma peça por slot, preserva as demais e permite conflito', async () => {
    stubApi()
    const { store } = renderRoute(<PartsPage />, { path: '/montar/pecas', route: '/montar/pecas?tipo=motherboard' })
    const conflict = await screen.findByRole('button', { name: /Adicionar à bancada: Machinist PR9/i })
    await userEvent.click(conflict)
    expect(store.getState().slots.motherboard).toBe('mb-machinist-pr9-x99')
    await userEvent.click(screen.getByRole('tab', { name: /Fontes/ }))
    await waitFor(() => expect(location()).toContain('tipo=psu'))
    await userEvent.click(screen.getAllByRole('button', { name: /^Adicionar à bancada/ })[0] as HTMLElement)
    expect(Object.keys(store.getState().slots).sort()).toEqual(['motherboard', 'psu'])
  })

  it('a ponte para o motor envia as peças da bancada como must_use_existing', async () => {
    const fetchMock = stubApi({ recommend: () => jsonResponse(listFixture) })
    const { store } = renderRoute(<PartsPage />, {
      path: '/montar/pecas',
      build: { slots: { cpu: 'cpu-intel-xeon-e5-2650-v4' } },
      extraRoutes: [{ path: '/montar/orcamento', element: <BudgetPage /> }],
    })
    await userEvent.click(screen.getByRole('button', { name: 'Completar o resto por um valor' }))
    expect(screen.getByText(/mantém as peças da bancada/)).toBeTruthy()
    await userEvent.type(screen.getByLabelText('Quanto você pretende gastar?'), '5000')
    await userEvent.click(screen.getByRole('button', { name: 'Completar montagem' }))
    expect(await screen.findByText('Completando com 1 peça escolhida')).toBeTruthy()
    expect(store.getState().budgetCents).toBe(500_000)
    const call = fetchMock.mock.calls.find(([url]) => String(url).includes('recommend'))
    expect(recommendBody(call)).toEqual({ budget_cents: 500_000, must_use_existing: ['cpu-intel-xeon-e5-2650-v4'] })
  })
})

describe('Início e Como funciona', () => {
  it('início comunica o valor, oferece os dois caminhos e usa contagens reais', async () => {
    stubApi()
    renderRoute(<HomePage />)
    expect(screen.getByRole('heading', { level: 1, name: 'O melhor PC que cabe no seu bolso' })).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Montar meu PC' })).toBeTruthy()
    expect(screen.getByRole('link', { name: 'Monte a partir dela' }).getAttribute('href')).toBe('/montar/pecas')
    // Só conta o que dá para comprar e usar, e o link abre exatamente essas peças.
    const cpus = catalogFixture.components.filter((component) => component.component_type === 'cpu')
    const ready = cpus.filter((component) => component.build_status === 'ready').length
    expect(ready).toBeLessThan(cpus.length)
    const strip = await screen.findByRole('link', { name: /Processadores/ })
    expect(strip.textContent).toBe(`Processadores (${ready})`)
    expect(strip.getAttribute('href')).toBe('/catalogo?tipo=cpu&situacao=prontas')
  })

  it('o link do início abre a lista com a mesma quantidade que ele promete', async () => {
    stubApi()
    renderRoute(<CatalogPage />, { path: '/catalogo', route: '/catalogo?tipo=cpu&situacao=prontas' })
    const ready = catalogFixture.components.filter((component) => component.component_type === 'cpu' && component.build_status === 'ready').length
    expect(await screen.findAllByRole('article')).toHaveLength(ready)
    expect(screen.getByRole('status').textContent).toBe(`${ready} peças encontradas`)
  })

  it('o exemplo do início é de R$ 3.000 no modo Seguro, e o link abre o mesmo PC', async () => {
    const fetchMock = stubApi({ recommend: () => jsonResponse(recommendFixture) })
    renderRoute(<HomePage />)
    const sample = await screen.findByRole('article', { name: 'O melhor PC até R$ 3.000' })
    const calls = fetchMock.mock.calls.filter(([url]) => String(url).includes('recommend'))
    expect(calls.map(recommendBody)).toEqual([{ budget_cents: 300_000, store_sold_only: true }])
    expect(screen.getByRole('link', { name: 'Abrir este PC com os links das lojas' }).getAttribute('href')).toBe('/montar/orcamento?orcamento=300000&modo=seguro')
    expect(screen.getByText(/^Exemplo real de R\$ 3\.000 no modo Seguro/)).toBeTruthy()
    // Cada linha usa a oferta da própria loja, a mesma que o motor somou.
    const gpu = catalogFixture.components.find((component) => component.id === recommendFixture.picks.at(-1)!.config.gpu!.id)!
    const offer = gpu.prices.find((price) => price.id === gpu.store_price_id)
    const row = within(sample).getByText(gpu.short_name).closest('li') as HTMLElement
    expect(within(row).getByText(offer ? formatBRL(offer.price_cents) : 'Sem preço')).toBeTruthy()
  })

  it('no celular, o exemplo abre inteiro com um toque, e o botão diz o que mostra', async () => {
    stubApi({ recommend: () => jsonResponse(recommendFixture) })
    renderRoute(<HomePage />)
    const sample = await screen.findByRole('article', { name: 'O melhor PC até R$ 3.000' })
    const rows = within(sample).getAllByRole('listitem').filter((item) => item.parentElement?.parentElement === sample).length
    const toggle = screen.getByRole('button', { name: `Ver o PC inteiro: as ${rows} peças` })
    expect(toggle.getAttribute('aria-expanded')).toBe('false')
    const folded = document.getElementById(toggle.getAttribute('aria-controls') ?? '')
    expect(folded?.contains(sample)).toBe(true)
    expect(folded?.hasAttribute('data-folded')).toBe(true)
    await userEvent.click(toggle)
    expect(screen.getByRole('button', { name: 'Mostrar menos' }).getAttribute('aria-expanded')).toBe('true')
    expect(folded?.hasAttribute('data-folded')).toBe(false)
  })

  it('sem resposta da API, o início segue sem o exemplo e sem o espaço guardado para ele', async () => {
    stubApi({ recommend: () => jsonResponse(errorValidation, 500) })
    const { container } = renderRoute(<HomePage />)
    await waitFor(() => expect(container.querySelector('[class*="sample"]')).toBeNull())
    expect(screen.queryByRole('article')).toBeNull()
    expect(screen.getByRole('button', { name: 'Montar meu PC' })).toBeTruthy()
  })

  it('o início acorda o servidor ao abrir, sem mostrar nada se falhar', async () => {
    const fetchMock = stubApi({ health: () => Promise.reject(new TypeError('offline')), recommend: () => jsonResponse(recommendFixture) })
    renderRoute(<HomePage />)
    await waitFor(() => expect(fetchMock.mock.calls.some(([url]) => String(url).endsWith('/health'))).toBe(true))
    await screen.findByRole('article', { name: 'O melhor PC até R$ 3.000' })
    expect(screen.queryByRole('alert')).toBeNull()
  })

  it('o formulário do início mostra valor, uso e modo, com atalhos do público e teclado numérico', () => {
    stubApi({ recommend: () => jsonResponse(recommendFixture) })
    renderRoute(<HomePage />)
    const input = screen.getByLabelText('Quanto você pretende gastar?')
    expect(input.getAttribute('inputmode')).toBe('numeric')
    expect(input.getAttribute('placeholder')).toBe('1.500')
    const presets = within(screen.getByRole('group', { name: 'Ou escolha um valor' })).getAllByRole('button')
    expect(presets.map((button) => button.textContent)).toEqual(['R$ 1.000', 'R$ 1.500', 'R$ 2.000', 'R$ 3.000'])
    const use = screen.getByRole('group', { name: 'Para que é o PC?' })
    expect((within(use).getByRole('radio', { name: 'Jogos' }) as HTMLInputElement).checked).toBe(true)
    const mode = screen.getByRole('group', { name: 'Como prefere comprar?' })
    expect((within(mode).getByRole('radio', { name: 'Econômico' }) as HTMLInputElement).checked).toBe(true)
    // A dica é só a da opção marcada, ligada ao grupo.
    expect(mode.getAttribute('aria-describedby')).toBeTruthy()
    expect(document.getElementById(mode.getAttribute('aria-describedby') ?? '')?.textContent).toContain('Menor preço')
    // O PIX fica para a página do orçamento.
    expect(screen.queryByRole('checkbox', { name: /PIX/ })).toBeNull()
  })

  it('no padrão (Econômico, Jogos), o início leva só o valor', async () => {
    stubApi({ recommend: () => jsonResponse(listFixture) })
    const { router } = renderRoute(<HomePage />, { extraRoutes: [{ path: '/montar/orcamento', element: <BudgetPage /> }] })
    await userEvent.click(screen.getByRole('button', { name: 'R$ 1.500' }))
    await waitFor(() => expect(router.state.location.pathname + router.state.location.search).toBe('/montar/orcamento?orcamento=150000'))
  })

  it('uso e modo escolhidos no início vão para a página do orçamento', async () => {
    const fetchMock = stubApi({ recommend: () => jsonResponse(listFixture) })
    const { router } = renderRoute(<HomePage />, { extraRoutes: [{ path: '/montar/orcamento', element: <BudgetPage /> }] })
    await userEvent.click(screen.getByRole('radio', { name: 'Estudo e trabalho' }))
    await userEvent.click(screen.getByRole('radio', { name: 'Seguro' }))
    expect(document.getElementById(screen.getByRole('group', { name: 'Como prefere comprar?' }).getAttribute('aria-describedby') ?? '')?.textContent).toContain('Só a própria loja ou loja oficial dentro da Shopee')
    await userEvent.type(screen.getByLabelText('Quanto você pretende gastar?'), '2000')
    await userEvent.click(screen.getByRole('button', { name: 'Montar meu PC' }))
    await waitFor(() => expect(router.state.location.pathname + router.state.location.search).toBe('/montar/orcamento?orcamento=200000&modo=seguro&uso=trabalho'))
    await waitFor(() => expect(recommendBody(fetchMock.mock.calls.filter(([url]) => String(url).includes('recommend')).at(-1))).toEqual({ budget_cents: 200_000, store_sold_only: true, usage: 'work' }))
  })

  it('se um kit com risco chegar ao exemplo do início, o risco aparece', async () => {
    stubApi({ recommend: () => jsonResponse(kitFixture) })
    renderRoute(<HomePage />)
    const sample = await screen.findByRole('article')
    for (const risk of kitFixture.picks[0]!.config.kit!.risks) expect(within(sample).getByText(risk)).toBeTruthy()
  })

  it('início leva o orçamento para a página de montagem', async () => {
    stubApi({ recommend: () => jsonResponse(listFixture) })
    renderRoute(<HomePage />, { extraRoutes: [{ path: '/montar/orcamento', element: <BudgetPage /> }] })
    await userEvent.type(screen.getByLabelText('Quanto você pretende gastar?'), '3.000')
    await userEvent.click(screen.getByRole('button', { name: 'Montar meu PC' }))
    expect(await screen.findByRole('heading', { name: 'Seu PC pelo valor que você tem' })).toBeTruthy()
  })

  it('como funciona usa a janela informada pela API', async () => {
    stubApi()
    renderRoute(<MethodPage />, { path: '/como-funciona' })
    expect(screen.getByRole('heading', { level: 1, name: 'Como o Montaê funciona' })).toBeTruthy()
    expect(screen.getByRole('heading', { name: 'A nota de desempenho' })).toBeTruthy()
    expect(await screen.findByText(new RegExp(`Depois de ${catalogFixture.catalog.max_price_age_days} dias`))).toBeTruthy()
    expect(screen.getByRole('heading', { name: 'O que ainda não fazemos' })).toBeTruthy()
  })

  it('como funciona diz de onde vem o preço e que ele tem data (C-02)', async () => {
    stubApi()
    renderRoute(<MethodPage />, { path: '/como-funciona' })
    expect(await screen.findByText(/lido na página da loja/)).toBeTruthy()
    expect(screen.getByText(/na data indicada/)).toBeTruthy()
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
    stubApi({ recommend: () => jsonResponse(listFixture) })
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

describe('Valor enviado antes de o React carregar', () => {
  it('monta com o texto do campo e explica um valor inválido', async () => {
    const fetchMock = stubApi({ recommend: () => jsonResponse(recommendFixture) })
    const first = renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?valor=5.000' })
    expect(await screen.findAllByRole('article')).not.toHaveLength(0)
    const sent = fetchMock.mock.calls.find(([url]) => String(url).includes('/mount/recommend'))?.[1]?.body
    expect(JSON.parse(String(sent))).toMatchObject({ budget_cents: 500_000 })
    first.unmount()
    renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?valor=abc' })
    expect(screen.getByText(/não é válido/)).toBeTruthy()
  })
})

describe('Páginas institucionais', () => {
  it.each([
    ['Privacidade', PrivacyPage],
    ['Contato', ContactPage],
    ['Aviso de afiliados', AffiliatesPage],
  ])('%s tem título próprio e o e-mail de contato', (title, Page) => {
    renderRoute(<Page />)
    expect(screen.getByRole('heading', { level: 1, name: title })).toBeTruthy()
    expect(document.title).toContain(title)
    expect(screen.getAllByRole('link', { name: CONTACT_EMAIL })[0]?.getAttribute('href')).toBe(`mailto:${CONTACT_EMAIL}`)
  })
})

describe('Trocar peça e lista de compras', () => {
  const config = recommendFixture.picks[0]!.config
  const ids = [config.cpu, config.motherboard, ...config.ram, ...config.storage, config.gpu, config.cooler, config.case, config.psu].flatMap((part) => (part ? [part.id] : []))
  const current = config.storage[0]!
  const others = catalogFixture.components.filter((c) => c.component_type === 'storage' && c.id !== current.id && c.price_in_stock === true && c.price_currency === 'BRL' && c.spec_conflicts.length === 0)
  const listRoute = { path: '/montar/lista', element: <PartsListPage /> }
  const option = (id: string, extra = {}) => ({ component_id: id, fit: null, problems: [], missing_component_types: [], ...extra })
  const ready = makeCheck({ compatibility: 'confirmed', missing_component_types: [], psu_assessment: config.psu_assessment as never, config: config as never })

  it('mostra o que serve com a diferença de preço e abre a lista com a troca', async () => {
    const [first, second, third] = others
    stubApi({
      recommend: () => jsonResponse(recommendFixture),
      options: () =>
        jsonResponse({
          component_type: 'storage',
          options: [option(current.id), option(first!.id), option(second!.id, { missing_component_types: ['cooler'] }), option(third!.id, { fit: 'incompatible' })],
        }),
      check: () => jsonResponse(ready),
    })
    const { router } = renderRoute(<BudgetPage />, { path: '/montar/orcamento', route: '/montar/orcamento?orcamento=500000&opcao=cheapest', extraRoutes: [listRoute] })
    await userEvent.click(await screen.findByRole('button', { name: 'Trocar armazenamento' }))
    const choice = await screen.findByRole('button', { name: new RegExp(`^${first!.short_name}.*(a mais|a menos|Mesmo preço)`) })
    expect(screen.getByRole('button', { name: /Vai precisar de cooler à parte/ })).toBeTruthy()
    // A incompatível e a atual não são sugeridas.
    expect(choice.closest('ul')!.children).toHaveLength(2)
    await userEvent.click(choice)
    expect(router.state.location.pathname + router.state.location.search).toBe(`/montar/lista?orcamento=500000&pecas=${encodeURIComponent(ids.map((id) => (id === current.id ? first!.id : id)).join(','))}`)
    expect(await screen.findByRole('article', { name: 'Lista de compras' })).toBeTruthy()
  })

  it('a lista leva as peças para a bancada, sem fingir que o motor as escolheu', async () => {
    stubApi({ check: () => jsonResponse(ready) })
    const { store } = renderRoute(<PartsListPage />, { path: '/montar/lista', route: `/montar/lista?pecas=${ids.slice(1).join(',')}&ja_tenho=${ids[0]}`, extraRoutes: [{ path: '/montar/pecas', element: <p>Bancada</p> }] })
    await userEvent.click(await screen.findByRole('button', { name: 'Editar na bancada' }))
    expect(store.getState().slots.cpu).toBe(config.cpu.id)
    expect(store.getState().owned).toEqual(['cpu'])
    expect(store.getState().origin).toEqual({ type: 'manual' })
  })

  it('lista incompleta diz o que falta e oferece completar', async () => {
    stubApi({ check: () => jsonResponse(makeCheck({ compatibility: 'confirmed', missing_component_types: ['cooler'] })) })
    renderRoute(<PartsListPage />, { path: '/montar/lista', route: `/montar/lista?pecas=${ids[0]},${ids[1]},peca-que-saiu` })
    expect(await screen.findByText('Falta escolher: cooler.')).toBeTruthy()
    expect(screen.getByText('Uma peça desta lista saiu do catálogo')).toBeTruthy()
    expect(screen.getByRole('link', { name: 'Completar a montagem' }).getAttribute('href')).toBe(`/montar/orcamento?pecas=${encodeURIComponent(`${ids[0]},${ids[1]}`)}`)
    expect(screen.queryByRole('article')).toBeNull()
  })

  it('link sem peças explica e oferece montar', async () => {
    stubApi()
    renderRoute(<PartsListPage />, { path: '/montar/lista' })
    expect(await screen.findByRole('heading', { name: 'Esta lista está vazia' })).toBeTruthy()
  })
})
