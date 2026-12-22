import { describe, expect, it } from 'vitest'
import { notIncluded } from './extras'

const labels = (...args: Parameters<typeof notIncluded>) => notIncluded(...args).map((extra) => extra.label)

describe('o que não entra na conta', () => {
  it('fala de espaço só quando o SSD novo é pequeno', () => {
    expect(labels({ storageGb: 120 })).toContain('Espaço para jogos')
    expect(labels({ storageGb: 240 })).not.toContain('Espaço para jogos')
    expect(labels()).not.toContain('Espaço para jogos')
  })

  it('trata a placa-mãe da pessoa como dela', () => {
    const wifi = (boardOwned: boolean) => notIncluded({ boardOwned }).find((extra) => extra.label === 'Internet sem cabo')?.text
    expect(wifi(true)).toContain('a sua placa-mãe')
    expect(wifi(false)).toContain('esta placa-mãe')
  })
})
