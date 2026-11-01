import { describe, expect, it } from 'vitest'
import type { ComponentOut } from '../../api/dto'
import catalogFixture from '../../test/fixtures/catalog.json'
import { parseCatalogResponse } from '../../api/guards'
import { makeComponent } from '../../test/factories'
import { FACETS, activeFilterCount, applyCatalogQuery, facetOptions, matchesSearch, normalizeText, readCatalogQuery, sortComponents, type CatalogQuery } from './filters'

const baseQuery: CatalogQuery = { category: 'all', search: '', facets: {}, price: '', sort: '' }
const catalog = parseCatalogResponse(catalogFixture)

describe('normalizeText', () => {
  it('normaliza caixa, acentos, espaços e separadores', () => {
    expect(normalizeText('  Intel Xeon E5-2650 V4 ')).toBe('intel xeon e5 2650 v4')
    expect(normalizeText('Placa-Mãe Gigabyte')).toBe('placa mae gigabyte')
    expect(normalizeText(null)).toBe('')
  })
})

describe('busca', () => {
  const cpu = makeComponent({ id: 'cpu-intel-xeon-e5-2650-v4', name: 'Processador Intel Xeon E5-2650 V4 30MB Cache', brand: 'Intel', specs: { cores: '12' } })

  it('ignora caixa, acentos e espaços extras', () => {
    expect(matchesSearch(cpu, 'Xeon e5 2650')).toBe(true)
    expect(matchesSearch(cpu, '  intel   XEON ')).toBe(true)
    expect(matchesSearch(cpu, 'ryzen')).toBe(false)
  })

  it('exige todos os termos, em qualquer ordem', () => {
    expect(matchesSearch(cpu, '2650 intel')).toBe(true)
    expect(matchesSearch(cpu, '2650 ryzen')).toBe(false)
  })

  it('encontra componentes reais do catálogo', () => {
    const result = applyCatalogQuery(catalog.components, { ...baseQuery, search: 'E5-2650 v4' })
    expect(result.map((component) => component.id)).toContain('cpu-intel-xeon-e5-2650-v4')
  })
})

describe('filtros por faceta', () => {
  it('oferece só valores presentes nos dados, com contagem', () => {
    const cpus = catalog.components.filter((component) => component.component_type === 'cpu')
    const socket = FACETS.cpu.find((facet) => facet.param === 'socket')
    expect(socket).toBeDefined()
    const options = facetOptions(cpus, socket as NonNullable<typeof socket>)
    const present = new Set(cpus.map((component) => component.socket))
    expect(options.every((option) => present.has(option.value))).toBe(true)
    expect(options.reduce((sum, option) => sum + option.count, 0)).toBe(cpus.length)
  })

  it('une marcas que diferem só na caixa', () => {
    const brand = FACETS.all.find((facet) => facet.param === 'marca')
    const options = facetOptions(
      [makeComponent({ id: 'a', brand: 'Machinist' }), makeComponent({ id: 'b', brand: 'MACHINIST' })],
      brand as NonNullable<typeof brand>,
    )
    expect(options).toHaveLength(1)
    expect(options[0]?.count).toBe(2)
  })

  it('separa formatos múltiplos do gabinete sem afirmar compatibilidade', () => {
    const cases = [makeComponent({ id: 'c1', component_type: 'case', specs: { form_factor: 'ATX, Micro-ATX' } }), makeComponent({ id: 'c2', component_type: 'case', specs: { form_factor: 'Mini-ITX' } })]
    const result = applyCatalogQuery(cases, { ...baseQuery, category: 'case', facets: { formato: 'Micro-ATX' } })
    expect(result.map((component) => component.id)).toEqual(['c1'])
  })

  it('filtra por preço registrado', () => {
    const list = [makeComponent({ id: 'com', price_cents: 100, price_currency: 'BRL' }), makeComponent({ id: 'sem' })]
    expect(applyCatalogQuery(list, { ...baseQuery, price: 'com' }).map((c) => c.id)).toEqual(['com'])
    expect(applyCatalogQuery(list, { ...baseQuery, price: 'sem' }).map((c) => c.id)).toEqual(['sem'])
  })
})

describe('ordenação', () => {
  const list: ComponentOut[] = [
    makeComponent({ id: 'caro', name: 'B caro', price_cents: 90_000, price_currency: 'BRL' }),
    makeComponent({ id: 'sem-z', name: 'Z sem preço' }),
    makeComponent({ id: 'barato', name: 'C barato', price_cents: 10_000, price_currency: 'BRL' }),
    makeComponent({ id: 'sem-a', name: 'A sem preço' }),
    makeComponent({ id: 'dolar', name: 'D dólar', price_cents: 1, price_currency: 'USD' }),
  ]

  it('preço crescente: sem preço e outra moeda por último, em ordem de nome', () => {
    expect(sortComponents(list, 'preco_asc').map((c) => c.id)).toEqual(['barato', 'caro', 'sem-a', 'dolar', 'sem-z'])
  })

  it('preço decrescente mantém sem preço por último', () => {
    expect(sortComponents(list, 'preco_desc').map((c) => c.id)).toEqual(['caro', 'barato', 'sem-a', 'dolar', 'sem-z'])
  })

  it('nome e ordem do catálogo', () => {
    expect(sortComponents(list, 'nome').map((c) => c.id)).toEqual(['sem-a', 'caro', 'barato', 'dolar', 'sem-z'])
    expect(sortComponents(list, '').map((c) => c.id)).toEqual(list.map((c) => c.id))
  })
})

describe('estado da URL', () => {
  const allowed = ['all', 'cpu', 'ram'] as const

  it('lê categoria, busca, filtros e ordenação', () => {
    const query = readCatalogQuery(new URLSearchParams('tipo=cpu&q=xeon&socket=LGA2011-3&ordem=preco_asc&preco=com'), allowed)
    expect(query).toEqual({ category: 'cpu', search: 'xeon', facets: { socket: 'LGA2011-3' }, price: 'com', sort: 'preco_asc' })
    expect(activeFilterCount(query)).toBe(3)
  })

  it('ignora categoria e valores desconhecidos', () => {
    const query = readCatalogQuery(new URLSearchParams('tipo=nada&ordem=aleatorio&preco=talvez'), allowed)
    expect(query).toEqual({ category: 'all', search: '', facets: {}, price: '', sort: '' })
  })

  it('ignora filtros de outra categoria', () => {
    const query = readCatalogQuery(new URLSearchParams('tipo=ram&socket=LGA2011-3&capacidade=16'), allowed)
    expect(query.facets).toEqual({ capacidade: '16' })
  })
})
