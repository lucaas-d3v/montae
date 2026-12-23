import { describe, expect, it } from 'vitest'
import { driverNotice, biosNotice, lengthNotice, pairNotice, pairingNotice, ramNotice, storageNotice } from './notices'

describe('avisos antes de comprar', () => {
  it('sem exigência, não avisa', () => {
    expect(biosNotice(null)).toBeNull()
    expect(biosNotice({ min_bios: null, bios_unlisted: false })).toBeNull()
    expect(lengthNotice(null, 'RX 580', 'Edge')).toBeNull()
  })

  it('avisa quando a placa de vídeo passa do processador, sem chamar de erro', () => {
    expect(pairingNotice(false, 'RTX 5060', 'Ryzen 3 3200G')).toBeNull()
    expect(pairingNotice(true, 'RTX 5060', 'Ryzen 3 3200G')).toMatch(/O PC funciona, .* economize na placa de vídeo\.$/)
    expect(pairingNotice(true, 'RTX 5060', 'Ryzen 3 3200G', true)).toMatch(/a sua RTX 5060 em jogos\. .*processador mais forte\.$/)
  })

  it('avisa do SSD pequeno e da pouca memória em PC com placa de vídeo', () => {
    expect(storageNotice(120)).toMatch(/^O SSD de 120 GB é pequeno\./)
    expect(storageNotice(240)).toBeNull()
    expect(storageNotice(null)).toBeNull()
    expect(ramNotice(8, true)).toMatch(/muitos jogos novos pedem 16 GB/)
    expect(ramNotice(8, false)).toBeNull()
    expect(ramNotice(16, true)).toBeNull()
    expect(ramNotice(null, true)).toBeNull()
  })

  it('avisa da placa sem ajustes de driver para jogos novos', () => {
    expect(driverNotice(undefined, 'RX 7600')).toBeNull()
    expect(driverNotice('legacy', 'RX 580')).toMatch(/^A RX 580 é de uma geração antiga:/)
  })

  it('avisa quando ninguém publica a BIOS', () => {
    expect(biosNotice({ min_bios: null, bios_unlisted: true })).toMatch(/pergunte ao vendedor se ela já liga com ele sem atualizar\.$/)
    expect(biosNotice({ min_bios: null, bios_unlisted: true }, true)).toMatch(/^O fabricante da sua placa-mãe/)
  })

  it('diz o limite do gabinete quando a loja não informa o comprimento da placa', () => {
    expect(lengthNotice({ max_length_mm: 260 }, 'RX 580', 'Keytime Edge')).toBe(
      'Antes de comprar, pergunte ao vendedor o comprimento da RX 580. A loja não informa, e o gabinete Keytime Edge aceita placa de até 260 mm.',
    )
  })

  it('sem limite do gabinete, diz que falta essa medida', () => {
    expect(lengthNotice({ max_length_mm: null }, 'RX 580', 'Zalman')).toMatch(/Não achamos quanto espaço o gabinete Zalman tem/)
  })

  it('quem já tem a placa mede, não pergunta ao vendedor', () => {
    expect(lengthNotice({ max_length_mm: 260 }, 'RX 580', 'Edge', true)).toMatch(/^Meça o comprimento da sua RX 580\./)
  })

  it('manda comprar os dois pentes juntos, sem prometer dual channel', () => {
    expect(pairNotice(false)).toBeNull()
    expect(pairNotice(true, true)).toBeNull()
    expect(pairNotice(true)).toMatch(/2 unidades no carrinho, do mesmo anúncio, na mesma compra/)
    expect(pairNotice(true)).toMatch(/mais provável/)
  })
})
