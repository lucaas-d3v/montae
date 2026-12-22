import { describe, expect, it } from 'vitest'
import { buyingParams, readBuying, readInt, readPage, recommendPath, withParams } from './url'

describe('url', () => {
  const params = new URLSearchParams('orcamento=300000&config_page=2&ruim=abc&neg=-3&vazio=&zero=0')

  it('lê inteiros e ignora o que não é inteiro não negativo', () => {
    expect(readInt(params, 'orcamento')).toBe(300_000)
    expect(readInt(params, 'ruim')).toBeNull()
    expect(readInt(params, 'neg')).toBeNull()
    expect(readInt(params, 'vazio', 7)).toBe(7)
    expect(readInt(params, 'ausente', 9)).toBe(9)
    expect(readInt(new URLSearchParams('x=99999999999999999999'), 'x')).toBeNull()
  })

  it('páginas têm mínimo 1', () => {
    expect(readPage(params, 'config_page')).toBe(2)
    expect(readPage(params, 'ausente')).toBe(1)
    expect(readPage(params, 'zero')).toBe(1)
    expect(readPage(params, 'ruim')).toBe(1)
  })

  it('o uso e o jeito de comprar vão e voltam pelo endereço', () => {
    const work = { pix: false, safe: true, work: true }
    const path = recommendPath(300_000, [], [], work)
    expect(path).toBe('/montar/orcamento?orcamento=300000&modo=seguro&uso=trabalho')
    expect(readBuying(new URLSearchParams(path.split('?')[1]))).toEqual(work)
    expect(buyingParams(readBuying(new URLSearchParams('uso=outro')))).toEqual({ pagar: null, modo: null, uso: null })
  })

  it('atualiza sem alterar a original e remove valores vazios', () => {
    const next = withParams(params, { config_page: 3, orcamento: null, ruim: '', novo: 'a b', indefinido: undefined })
    expect(next.get('config_page')).toBe('3')
    expect(next.has('orcamento')).toBe(false)
    expect(next.has('ruim')).toBe(false)
    expect(next.get('novo')).toBe('a b')
    expect(params.get('config_page')).toBe('2')
  })
})
