import { afterEach, describe, expect, it, vi } from 'vitest'
import { budgetBand, startAnalytics, trackOffer, trackRecommendation } from './analytics'

const scripts = () => document.head.querySelectorAll('script')

afterEach(() => {
  scripts().forEach((script) => script.remove())
  delete window.umami
})

describe('analytics', () => {
  it('não carrega nada sem as duas variáveis', () => {
    startAnalytics(undefined, undefined)
    startAnalytics('/stats/script.js', undefined)
    startAnalytics('', 'id')
    expect(scripts()).toHaveLength(0)
    expect(() => trackRecommendation(300_000)).not.toThrow()
  })

  it('carrega o script sem enviar a query', () => {
    startAnalytics('/stats/script.js', 'site-1')
    const script = scripts()[0]
    expect(script?.getAttribute('src')).toBe('/stats/script.js')
    expect(script?.dataset).toMatchObject({ websiteId: 'site-1', excludeSearch: 'true', doNotTrack: 'true' })
  })

  it('envia só a faixa de orçamento, a loja e a categoria', () => {
    const track = vi.fn()
    window.umami = { track }
    trackRecommendation(351_346)
    trackOffer('KaBuM!', 'cpu')
    expect(track.mock.calls).toEqual([
      ['recomendacao', { faixa: 'R$ 3.000 a R$ 3.999' }],
      ['oferta', { loja: 'KaBuM!', categoria: 'cpu' }],
    ])
  })

  it.each([
    [0, 'até R$ 999'],
    [99_999, 'até R$ 999'],
    [100_000, 'R$ 1.000 a R$ 1.999'],
    [999_999, 'R$ 9.000 a R$ 9.999'],
    [1_000_000, 'R$ 10.000 ou mais'],
  ])('faixa de %i centavos', (cents, band) => {
    expect(budgetBand(cents)).toBe(band)
  })
})
