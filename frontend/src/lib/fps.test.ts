import { describe, expect, it } from 'vitest'
import catalog from '../test/fixtures/catalog.json'
import { FPS_TESTS, fpsFor, fpsText } from './fps'

describe('FPS publicado', () => {
  it('cada placa do catálogo aparece no máximo uma vez, e todo teste é de placa que existe', () => {
    const ids = FPS_TESTS.flatMap((test) => test.ids)
    expect(new Set(ids).size).toBe(ids.length)
    const gpus = catalog.components.filter((component) => component.component_type === 'gpu').map((component) => component.id)
    for (const id of ids) expect(gpus).toContain(id)
  })

  it('todo número tem página, qualidade e data', () => {
    for (const { source, results } of FPS_TESTS) {
      expect(source.published).toMatch(/^\d{4}-\d{2}-\d{2}$/)
      for (const result of results) {
        expect(result.url).toMatch(/^https:\/\//)
        expect(result.settings).not.toBe('')
        expect(Number.isInteger(result.fps) && result.fps > 0).toBe(true)
      }
    }
  })

  it('placa sem teste não ganha número', () => {
    expect(fpsFor('gpu-rx550-4gb')).toBeNull()
    expect(fpsFor(null)).toBeNull()
  })

  it('a frase diz a resolução e a qualidade', () => {
    expect(fpsText(fpsFor('gpu-vinik-rx580-8gb')!)).toBe('Em Full HD, testes publicados mediram na RX 580 191 FPS em Counter-Strike 2 (qualidade mínima), 131 FPS em Fortnite (qualidade baixa) e 67 FPS em Red Dead Redemption 2 (qualidade média).')
    expect(fpsText(fpsFor('gpu-vinik-rx580-8gb')!, 'gpu-vinik-rx580-8gb')).toMatch(/A deste PC é uma versão um pouco mais fraca\.$/)
    expect(fpsText(fpsFor('gpu-husky-alpha-rx580-8gb')!, 'gpu-husky-alpha-rx580-8gb')).not.toContain('mais fraca')
    expect(fpsText(fpsFor('gpu-pcyes-rtx4060-8gb')!)).toMatch(/FPS em Call of Duty: Black Ops 7, com DLSS ou FSR em Qualidade\.$/)
  })
})
