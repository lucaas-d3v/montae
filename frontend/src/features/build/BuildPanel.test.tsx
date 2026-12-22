import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { CatalogResponse } from '../../api/dto'
import { jsonResponse, renderRoute, resetStores, stubApi } from '../../test/helpers'
import { makeCheck, makeComponent } from '../../test/factories'
import { BuildPanel } from './BuildPanel'

const CATALOG: CatalogResponse = {
  kits: [],
  components: [
    makeComponent({ id: 'cpu-a', name: 'CPU Alfa', price_cents: 69_999, pix_price_cents: 59_499, price_currency: 'BRL', price_store: 'KaBuM!', price_updated_at: '2026-10-25T16:47:22Z', price_in_stock: true, price_origin: 'manual' }),
    makeComponent({ id: 'cpu-completa', name: 'CPU Completa', price_cents: 40_000, price_currency: 'BRL', specs: { integrated_graphics: 'yes' }, included_cooler: { name: 'Cooler da Caixa', height_mm: 54, source_url: 'https://loja.test/cpu', height_source_url: 'https://loja.test/cooler', checked_at: '2026-12-22' } }),
    makeComponent({ id: 'ram-a', component_type: 'ram', name: 'RAM Sem Preço', specs: { ram_type: 'DDR4' } }),
    makeComponent({ id: 'mb-a', component_type: 'motherboard', name: 'Placa Conflito', price_cents: 31_200, price_currency: 'BRL', spec_conflicts: ['Título diverge.'] }),
    makeComponent({ id: 'psu-a', component_type: 'psu', name: 'Fonte Alfa', price_cents: 19_711, price_currency: 'BRL' }),
    makeComponent({ id: 'gpu-esgotada', component_type: 'gpu', name: 'GPU Esgotada', price_cents: 62_111, price_currency: 'BRL', price_store: 'KaBuM!', price_in_stock: false, price_origin: 'manual', price_updated_at: '2026-10-25T16:47:22Z' }),
    makeComponent({ id: 'case-sem-estoque', component_type: 'case', name: 'Gabinete Sem Estoque', price_cents: 15_554, price_currency: 'BRL', price_store: 'KaBuM!', price_in_stock: null, price_origin: 'manual', price_updated_at: '2026-10-25T16:47:22Z' }),
  ],
  catalog: { state: 'loaded', format_version: 1, updated_at: null, component_count: 7, price_count: 6, fresh_price_days: 7, max_price_age_days: 36_500, explanation: null },
  explanation: null,
}

beforeEach(() => {
  resetStores()
  stubApi({ catalog: () => jsonResponse(CATALOG) })
})
afterEach(() => vi.unstubAllGlobals())

describe('BuildPanel', () => {
  it('apresenta os oito slots vazios, sem afirmar nada', async () => {
    renderRoute(<BuildPanel />)
    const panel = screen.getByRole('complementary', { name: 'Bancada de montagem' })
    expect(within(panel).getAllByText('Vazio')).toHaveLength(8)
    for (const name of ['Processador', 'Placa-mãe', 'Memória RAM', 'Armazenamento', 'Placa de vídeo', 'Cooler', 'Gabinete', 'Fonte']) {
      expect(within(panel).getByText(new RegExp(name))).toBeTruthy()
    }
    expect(screen.queryByText(/ompat/)).toBeNull()
    await waitFor(() => expect(within(panel).getByRole('link', { name: 'Escolher processador' }).getAttribute('href')).toBe('/montar/pecas?tipo=cpu'))
  })

  it('mostra nome, preço e soma dos preços registrados', async () => {
    renderRoute(<BuildPanel />, { build: { slots: { cpu: 'cpu-a', psu: 'psu-a' }, budgetCents: 100_000 } })
    expect(await screen.findByRole('link', { name: 'CPU Alfa' })).toBeTruthy()
    expect(screen.getByRole('link', { name: 'CPU Alfa' }).getAttribute('href')).toBe('/catalogo/cpu-a')
    expect(screen.getByText(/R\$ 699,99 · KaBuM!/)).toBeTruthy()
    // O PIX aparece ao lado, e a soma continua no preço normal.
    expect(screen.getByText('R$ 594,99 no PIX')).toBeTruthy()
    expect(screen.getAllByText('R$ 897,10').length).toBeGreaterThan(0)
    expect(screen.getByText('Sobra no orçamento')).toBeTruthy()
    expect(screen.getByText('+R$ 102,90')).toBeTruthy()
    expect(screen.getByText(/Confira antes de comprar/)).toBeTruthy()
  })

  it('cooler da caixa e vídeo integrado não contam como peça faltando', async () => {
    renderRoute(<BuildPanel />, { build: { slots: { cpu: 'cpu-completa' } } })
    expect(await screen.findByText('Cooler da Caixa, que vem com o processador')).toBeTruthy()
    expect(screen.getByText('Vem na caixa')).toBeTruthy()
    expect(screen.getByText('O processador tem vídeo integrado')).toBeTruthy()
    expect(screen.getByText('Opcional')).toBeTruthy()
    expect(screen.getByText('1/6 peças')).toBeTruthy()
  })

  it('escolher uma placa de vídeo volta a contá-la', async () => {
    renderRoute(<BuildPanel />, { build: { slots: { cpu: 'cpu-completa', gpu: 'gpu-esgotada' } } })
    expect(await screen.findByText('2/7 peças')).toBeTruthy()
    expect(screen.queryByText('Opcional')).toBeNull()
  })

  it('marcar como já tenho tira a peça do total e separa as listas no link', async () => {
    const { store } = renderRoute(<BuildPanel />, { build: { slots: { cpu: 'cpu-a', psu: 'psu-a' }, budgetCents: 100_000 } })
    expect(await screen.findByText('Soma das peças')).toBeTruthy()
    await userEvent.click(screen.getByRole('button', { name: 'Vou comprar: marcar fonte como já tenho' }))
    expect(store.getState().owned).toEqual(['psu'])
    expect(screen.getByText('Falta comprar')).toBeTruthy()
    expect(screen.getAllByText('R$ 699,99').length).toBeGreaterThan(0)
    expect(screen.queryByText('R$ 897,10')).toBeNull()
    expect(screen.getByText('Você já tem')).toBeTruthy()
    const link = screen.getByRole('link', { name: /Completar a montagem/ })
    expect(link.getAttribute('href')).toBe('/montar/orcamento?orcamento=100000&pecas=cpu-a&ja_tenho=psu-a')
    // Alternar de volta devolve a peça ao total.
    await userEvent.click(screen.getByRole('button', { name: 'Já tenho: marcar fonte como vou comprar' }))
    expect(store.getState().owned).toEqual([])
    expect(screen.getByText('Soma das peças')).toBeTruthy()
    expect(screen.getAllByText('R$ 897,10').length).toBeGreaterThan(0)
  })

  it('peça já tenho sem preço não deixa o subtotal incompleto', async () => {
    renderRoute(<BuildPanel />, { build: { slots: { cpu: 'cpu-a', ram: 'ram-a' }, owned: ['ram'] } })
    expect(await screen.findByRole('link', { name: 'CPU Alfa' })).toBeTruthy()
    expect(screen.queryByText(/Subtotal incompleto/)).toBeNull()
    expect(screen.getByText('Falta comprar')).toBeTruthy()
  })

  it('mostra desde quando os preços foram vistos (C-02)', async () => {
    renderRoute(<BuildPanel />, { build: { slots: { cpu: 'cpu-a' } } })
    expect(await screen.findByText(/vistos nas lojas desde 25\/10\/2026/)).toBeTruthy()
  })

  it('peça esgotada nunca aparece como comprável, e o subtotal avisa', async () => {
    renderRoute(<BuildPanel />, { build: { slots: { cpu: 'cpu-a', gpu: 'gpu-esgotada', case: 'case-sem-estoque' } } })
    await screen.findByRole('link', { name: 'GPU Esgotada' })
    expect(screen.getByText('Indisponível')).toBeTruthy()
    expect(screen.getByText('Estoque não informado')).toBeTruthy()
    expect(screen.getByText(/Inclui 1 peça indisponível na última verificação/)).toBeTruthy()
    expect(screen.getByText(/Inclui 1 peça sem estoque informado/)).toBeTruthy()
  })

  it('peça sem preço: estado próprio e subtotal incompleto', async () => {
    renderRoute(<BuildPanel />, { build: { slots: { cpu: 'cpu-a', ram: 'ram-a' }, budgetCents: 100_000 } })
    expect(await screen.findByText('Sem preço')).toBeTruthy()
    expect(screen.getByText(/Subtotal incompleto: 1 peça sem preço registrado/)).toBeTruthy()
    expect(screen.queryByText('Sobra no orçamento')).toBeNull()
  })

  it('conflito e peça fora do catálogo aparecem como dados insuficientes', async () => {
    renderRoute(<BuildPanel />, { build: { slots: { motherboard: 'mb-a', storage: 'id-que-sumiu' } } })
    await screen.findByRole('link', { name: 'Placa Conflito' })
    expect(screen.getAllByText('Dados insuficientes')).toHaveLength(2)
    expect(screen.getByText('id-que-sumiu')).toBeTruthy()
  })

  it('uma peça só não é chamada de compatível', async () => {
    renderRoute(<BuildPanel />, { build: { slots: { cpu: 'cpu-a' } } })
    expect(await screen.findByText('Ainda não há peças para comparar')).toBeTruthy()
    expect(screen.getByText(/Falta escolher: placa-mãe, memória RAM, .* e fonte\./)).toBeTruthy()
    expect(screen.queryByText(/Peças compatíveis/)).toBeNull()
  })

  it('envia só as peças que estão no catálogo e mostra a incompatibilidade, também na barra', async () => {
    const fetchMock = stubApi({
      catalog: () => jsonResponse(CATALOG),
      check: () =>
        jsonResponse(
          makeCheck({
            compatibility: 'incompatible',
            compatibility_checks: [{ rule: 'cpu_motherboard', status: 'incompatible', reason: 'socket mismatch', code: 'socket_mismatch' }],
          }),
        ),
    })
    renderRoute(<BuildPanel />, { build: { slots: { cpu: 'cpu-a', motherboard: 'mb-a', storage: 'id-que-sumiu' } } })
    expect(await screen.findAllByText('Há peças incompatíveis entre si')).toHaveLength(2)
    expect(screen.getByText(/O socket do processador e o da placa-mãe são diferentes/)).toBeTruthy()
    const call = fetchMock.mock.calls.find(([url]) => String(url).includes('/mount/check'))
    expect(JSON.parse(String(call?.[1]?.body))).toEqual({ component_ids: ['cpu-a', 'mb-a'] })
  })

  it('avisa quando o processador não acompanha a placa de vídeo', async () => {
    stubApi({ catalog: () => jsonResponse(CATALOG), check: () => jsonResponse(makeCheck({ gpu_outpaces_cpu: true })) })
    renderRoute(<BuildPanel />, { build: { slots: { cpu: 'cpu-a', gpu: 'gpu-esgotada' } } })
    expect(await screen.findByText(/não acompanha a GPU Esgotada em jogos\. O PC funciona/)).toBeTruthy()
  })

  it('ao trocar uma peça, o resultado anterior some até o motor responder', async () => {
    let answer: (response: Response) => void = () => undefined
    let calls = 0
    stubApi({
      catalog: () => jsonResponse(CATALOG),
      check: () => {
        calls += 1
        if (calls === 1) return jsonResponse(makeCheck({ compatibility: 'confirmed' }))
        return new Promise<Response>((resolve) => {
          answer = resolve
        })
      },
    })
    const { store } = renderRoute(<BuildPanel />, { build: { slots: { cpu: 'cpu-a', motherboard: 'mb-a' } } })
    expect(await screen.findByText('Sem incompatibilidade até aqui')).toBeTruthy()
    store.dispatch({ type: 'setSlot', slot: 'psu', componentId: 'psu-a', name: 'Fonte Alfa' })
    expect(await screen.findByText('Conferindo as peças…')).toBeTruthy()
    expect(screen.queryByText('Sem incompatibilidade até aqui')).toBeNull()
    await waitFor(() => expect(calls).toBe(2))
    answer(jsonResponse(makeCheck({ compatibility: 'unknown' })))
    expect(await screen.findByText('Compatibilidade não confirmada')).toBeTruthy()
  })

  it('sem resposta do motor, diz que não verificou e permite tentar de novo', async () => {
    let online = false
    stubApi({
      catalog: () => jsonResponse(CATALOG),
      check: () => {
        if (!online) throw new TypeError('failed to fetch')
        return jsonResponse(makeCheck({ compatibility: 'confirmed' }))
      },
    })
    renderRoute(<BuildPanel />, { build: { slots: { cpu: 'cpu-a', motherboard: 'mb-a' } } })
    expect(await screen.findByText('Compatibilidade não verificada')).toBeTruthy()
    online = true
    await userEvent.click(screen.getByRole('button', { name: 'Verificar de novo' }))
    expect(await screen.findByText('Sem incompatibilidade até aqui')).toBeTruthy()
  })

  it('configuração do motor sem alterações aponta para a avaliação; trocar desfaz o vínculo', async () => {
    const { store } = renderRoute(<BuildPanel />, {
      build: { slots: { cpu: 'cpu-a' }, origin: { type: 'config', configId: 'c|1', budgetCents: 300_000 } },
    })
    expect(await screen.findByText('Montagem do Montaê, sem alterações')).toBeTruthy()
    expect(screen.getByRole('link', { name: 'Ver a avaliação' }).getAttribute('href')).toBe('/montar/orcamento?orcamento=300000&config=c%7C1')
    store.dispatch({ type: 'setSlot', slot: 'psu', componentId: 'psu-a', name: 'Fonte Alfa' })
    expect(await screen.findByText('Ainda não há peças para comparar')).toBeTruthy()
  })

  it('a avaliação de uma montagem com peça já tenho continua contando essa peça', async () => {
    renderRoute(<BuildPanel />, {
      build: { slots: { cpu: 'cpu-a', psu: 'psu-a' }, owned: ['psu'], origin: { type: 'config', configId: 'c|1', budgetCents: 300_000 } },
    })
    const link = await screen.findByRole('link', { name: 'Ver a avaliação' })
    expect(link.getAttribute('href')).toBe('/montar/orcamento?orcamento=300000&ja_tenho=psu-a&config=c%7C1')
  })

  it('o botão de já tenho diz o estado no nome, sem repetir em aria-pressed', async () => {
    renderRoute(<BuildPanel />, { build: { slots: { psu: 'psu-a' }, owned: ['psu'] } })
    const toggle = await screen.findByRole('button', { name: 'Já tenho: marcar fonte como vou comprar' })
    expect(toggle.getAttribute('aria-pressed')).toBeNull()
  })

  it('remove, limpa e desfaz', async () => {
    const { store } = renderRoute(<BuildPanel />, { build: { slots: { cpu: 'cpu-a', psu: 'psu-a' } } })
    await screen.findByRole('link', { name: 'CPU Alfa' })
    await userEvent.click(screen.getByRole('button', { name: 'Remover processador da bancada' }))
    expect(store.getState().slots).toEqual({ psu: 'psu-a' })
    expect(screen.getByRole('status').textContent).toContain('removido')
    await userEvent.click(screen.getByRole('button', { name: 'Limpar bancada' }))
    expect(store.getState().slots).toEqual({})
    await userEvent.click(screen.getByRole('button', { name: 'Desfazer' }))
    expect(store.getState().slots).toEqual({ psu: 'psu-a' })
  })

  it('a barra expansível controla a área e Esc devolve o foco', async () => {
    renderRoute(<BuildPanel />)
    const toggle = screen.getByRole('button', { name: /Abrir bancada/ })
    expect(toggle.getAttribute('aria-expanded')).toBe('false')
    await userEvent.click(toggle)
    expect(toggle.getAttribute('aria-expanded')).toBe('true')
    expect(document.getElementById(String(toggle.getAttribute('aria-controls')))).toBeTruthy()
    await userEvent.keyboard('{Escape}')
    expect(toggle.getAttribute('aria-expanded')).toBe('false')
    expect(document.activeElement).toBe(toggle)
  })

  it('falha do catálogo é explicada, sem perder os ids', async () => {
    resetStores()
    stubApi({ catalog: () => jsonResponse({ error_code: 'HTTP_500', message: 'x', details: null }, 500) })
    renderRoute(<BuildPanel />, { build: { slots: { cpu: 'cpu-a' } } })
    expect(await screen.findByText(/Não foi possível carregar o catálogo/)).toBeTruthy()
    expect(screen.getByText('cpu-a')).toBeTruthy()
  })
})
