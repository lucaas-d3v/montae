import { describe, expect, it } from 'vitest'
import { notIncluded, shippingText, type Purchase } from './extras'

const labels = (...args: Parameters<typeof notIncluded>) => notIncluded(...args).map((extra) => extra.label)

describe('o que não entra na conta', () => {
  it('fala de espaço só no SSD de tamanho médio: o pequeno tem aviso antes do total', () => {
    expect(labels({ storageGb: 120 })).not.toContain('Espaço no SSD')
    expect(labels({ storageGb: 240 })).toContain('Espaço no SSD')
    expect(labels({ storageGb: 480 })).not.toContain('Espaço no SSD')
    expect(labels()).not.toContain('Espaço no SSD')
  })

  it('trata a placa-mãe da pessoa como dela', () => {
    const wifi = (boardOwned: boolean) => notIncluded({ boardOwned }).find((extra) => extra.label === 'Internet sem cabo')?.text
    expect(wifi(true)).toContain('a sua placa-mãe')
    expect(wifi(false)).toContain('esta placa-mãe')
  })

  it('conta vendedores, e não lojas nem peças', () => {
    const own = (store: string): Purchase => ({ store, sold_by: 'store', seller: null })
    const partner = (seller: string | null): Purchase => ({ store: 'KaBuM!', sold_by: 'partner', seller })
    expect(shippingText(null)).toBe('cada loja cobra o seu.')
    expect(shippingText([own('KaBuM!')])).toBe('o vendedor cobra à parte.')
    expect(shippingText([own('KaBuM!'), own('KaBuM!')])).toBe('tudo sai do mesmo vendedor, que cobra à parte.')
    expect(shippingText([own('KaBuM!'), own('Terabyte'), partner('A'), partner('A'), partner('B')])).toMatch(/^a compra se divide em 4 vendedores \(KaBuM! e Terabyte; dentro da KaBuM!, A e B\)\./)
    // O mesmo nome dentro da KaBuM! é outra compra.
    expect(shippingText([own('Terabyte'), partner('Terabyte')])).toContain('em 2 vendedores')
    // Sem saber quem vende, o número é um mínimo.
    expect(shippingText([own('KaBuM!'), partner(null)])).toContain('em pelo menos 1 vendedor (KaBuM!)')
    expect(shippingText([partner(null)])).toBe('cada vendedor cobra o seu.')
  })
})
