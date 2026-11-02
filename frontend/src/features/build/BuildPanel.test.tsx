import { screen, waitFor, within } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { afterEach, beforeEach, describe, expect, it, vi } from 'vitest'
import type { CatalogResponse } from '../../api/dto'
import { jsonResponse, renderRoute, resetStores, stubApi } from '../../test/helpers'
import { makeComponent } from '../../test/factories'
import { BuildPanel } from './BuildPanel'
import { MANUAL_NOTICE } from './manualNotice'

const CATALOG: CatalogResponse = {
  components: [
    makeComponent({ id: 'cpu-a', name: 'CPU Alfa', price_cents: 69_999, price_currency: 'BRL', price_store: 'KaBuM!', price_updated_at: '2026-10-25T16:47:22Z', price_in_stock: true, price_origin: 'manual' }),
    makeComponent({ id: 'ram-a', component_type: 'ram', name: 'RAM Sem Preço', specs: { ram_type: 'DDR4' } }),
    makeComponent({ id: 'mb-a', component_type: 'motherboard', name: 'Placa Conflito', price_cents: 31_200, price_currency: 'BRL', spec_conflicts: ['Título diverge.'] }),
    makeComponent({ id: 'psu-a', component_type: 'psu', name: 'Fonte Alfa', price_cents: 19_711, price_currency: 'BRL' }),
    makeComponent({ id: 'gpu-esgotada', component_type: 'gpu', name: 'GPU Esgotada', price_cents: 62_111, price_currency: 'BRL', price_store: 'KaBuM!', price_in_stock: false, price_origin: 'manual', price_updated_at: '2026-10-25T16:47:22Z' }),
    makeComponent({ id: 'case-sem-estoque', component_type: 'case', name: 'Gabinete Sem Estoque', price_cents: 15_554, price_currency: 'BRL', price_store: 'KaBuM!', price_in_stock: null, price_origin: 'manual', price_updated_at: '2026-10-25T16:47:22Z' }),
  ],
  catalog: { state: 'loaded', format_version: 1, updated_at: null, component_count: 6, price_count: 5, max_price_age_days: 36_500, explanation: null },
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
    expect(screen.queryByText(MANUAL_NOTICE)).toBeNull()
    await waitFor(() => expect(within(panel).getByRole('link', { name: 'Escolher processador' }).getAttribute('href')).toBe('/montar/pecas?tipo=cpu'))
  })

  it('mostra nome, preço e soma dos preços registrados', async () => {
    renderRoute(<BuildPanel />, { build: { slots: { cpu: 'cpu-a', psu: 'psu-a' }, budgetCents: 100_000 } })
    expect(await screen.findByRole('link', { name: 'CPU Alfa' })).toBeTruthy()
    expect(screen.getByRole('link', { name: 'CPU Alfa' }).getAttribute('href')).toBe('/catalogo/cpu-a')
    expect(screen.getByText(/R\$ 699,99 · KaBuM!/)).toBeTruthy()
    expect(screen.getAllByText('R$ 897,10').length).toBeGreaterThan(0)
    expect(screen.getByText('Sobra no orçamento')).toBeTruthy()
    expect(screen.getByText('+R$ 102,90')).toBeTruthy()
    expect(screen.getByText(/Não é cotação garantida/)).toBeTruthy()
  })

  it('mostra a origem e a data da verificação do preço (C-02)', async () => {
    renderRoute(<BuildPanel />, { build: { slots: { cpu: 'cpu-a' } } })
    expect(await screen.findByText('Coleta manual · verificado em 25/10/2026')).toBeTruthy()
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

  it('montagem manual nunca afirma compatibilidade', async () => {
    renderRoute(<BuildPanel />, { build: { slots: { cpu: 'cpu-a' } } })
    expect(await screen.findByText(MANUAL_NOTICE)).toBeTruthy()
    expect(screen.queryByText(/Compatibilidade confirmada/)).toBeNull()
  })

  it('configuração do motor sem alterações aponta para a avaliação; trocar desfaz o vínculo', async () => {
    const { store } = renderRoute(<BuildPanel />, {
      build: { slots: { cpu: 'cpu-a' }, origin: { type: 'config', configId: 'c|1', budgetCents: 300_000 } },
    })
    expect(await screen.findByText('Configuração do motor, sem alterações')).toBeTruthy()
    expect(screen.getByRole('link', { name: 'Ver a avaliação do motor' }).getAttribute('href')).toBe('/montar/orcamento?orcamento=300000&config=c%7C1')
    store.dispatch({ type: 'setSlot', slot: 'psu', componentId: 'psu-a', name: 'Fonte Alfa' })
    expect(await screen.findByText(MANUAL_NOTICE)).toBeTruthy()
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
