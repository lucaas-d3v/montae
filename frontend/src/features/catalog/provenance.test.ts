import { describe, expect, it } from 'vitest'
import { provenanceInline, provenanceText } from './provenance'

// 13:45 UTC é 10:45 em São Paulo: o dia não muda pelo fuso.
const VERIFIED = '2026-11-01T13:45:17Z'

describe('procedência do preço (C-02)', () => {
  it('diz que o preço é de coleta manual e quando foi verificado', () => {
    expect(provenanceText('manual', VERIFIED)).toBe('Coleta manual · verificado em 01/11/2026')
  })

  it('não presume a origem quando a API não a informa', () => {
    expect(provenanceText(null, VERIFIED)).toBe('Origem não informada · verificado em 01/11/2026')
  })

  it('identifica API e feed oficiais', () => {
    expect(provenanceText('feed', VERIFIED)).toBe('Feed oficial da loja · verificado em 01/11/2026')
    expect(provenanceInline('api', VERIFIED)).toBe('api oficial da loja, verificado em 01/11/2026')
  })

  it('sem data, mostra só a origem', () => {
    expect(provenanceText('manual', null)).toBe('Coleta manual')
  })

  it('tem uma forma curta para a linha de preço', () => {
    expect(provenanceInline('manual', VERIFIED)).toBe('coleta manual, verificado em 01/11/2026')
    expect(provenanceInline(null, VERIFIED)).toBe('origem não informada, verificado em 01/11/2026')
  })
})
