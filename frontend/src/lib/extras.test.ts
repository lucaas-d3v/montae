import { describe, expect, it } from 'vitest'
import { notIncluded } from './extras'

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
})
