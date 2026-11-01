import { describe, expect, it } from 'vitest'
import { formatBRL, formatSignedBRL, parseBRLInput, sumCents } from './money'

describe('parseBRLInput', () => {
  it.each([
    ['3000', 300_000],
    ['3.000', 300_000],
    ['3.000,00', 300_000],
    ['3000,5', 300_050],
    ['3000,50', 300_050],
    ['1500.50', 150_050],
    ['R$ 2.500,00', 250_000],
    ['r$2500', 250_000],
    ['  1.234.567,89 ', 123_456_789],
    ['0', 0],
    ['0,99', 99],
    [',50', 50],
  ])('interpreta %s', (input, cents) => {
    expect(parseBRLInput(input)).toBe(cents)
  })

  it.each(['', '   ', 'abc', '-100', '10,999', '1.2.3', '12,34,56', '1,000,00', '3000 reais', '1e5'])('rejeita %j', (input) => {
    expect(parseBRLInput(input)).toBeNull()
  })

  it('não perde centavos por ponto flutuante', () => {
    expect(parseBRLInput('1,10')).toBe(110)
    expect(parseBRLInput('19,99')).toBe(1999)
    expect(parseBRLInput('4,35')).toBe(435)
  })

  it('rejeita valores fora da faixa segura', () => {
    expect(parseBRLInput('999999999999999999')).toBeNull()
  })
})

describe('formatBRL', () => {
  it('usa o padrão brasileiro', () => {
    expect(formatBRL(0)).toBe('R$ 0,00')
    expect(formatBRL(5)).toBe('R$ 0,05')
    expect(formatBRL(69_999)).toBe('R$ 699,99')
    expect(formatBRL(281_484)).toBe('R$ 2.814,84')
    expect(formatBRL(123_456_789)).toBe('R$ 1.234.567,89')
  })

  it('recusa valor que não seja centavo inteiro', () => {
    expect(() => formatBRL(10.5)).toThrow(TypeError)
  })
})

describe('formatSignedBRL', () => {
  it('explicita o sinal', () => {
    expect(formatSignedBRL(18_516)).toBe('+R$ 185,16')
    expect(formatSignedBRL(-100)).toBe('-R$ 1,00')
    expect(formatSignedBRL(0)).toBe('R$ 0,00')
  })
})

describe('sumCents', () => {
  it('soma inteiros', () => {
    expect(sumCents([69_999, 31_200, 1])).toBe(101_200)
    expect(sumCents([])).toBe(0)
  })

  it('recusa fração e overflow', () => {
    expect(() => sumCents([0.1, 0.2])).toThrow(TypeError)
    expect(() => sumCents([Number.MAX_SAFE_INTEGER, 1])).toThrow(RangeError)
  })
})
