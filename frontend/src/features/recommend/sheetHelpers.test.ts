import { describe, expect, it } from 'vitest'
import { parseBuildConfig } from '../../api/guards'
import recommendFixture from '../../test/fixtures/recommend-500000.json'
import kitFixture from '../../test/fixtures/recommend-90000-kit.json'
import { beforePaying, whatsappHref, windowsNote } from './sheetHelpers'

describe('sheetHelpers', () => {
  it('sem risco, parceiro nem importado, o checklist fica vazio', () => {
    expect(beforePaying([], false)).toEqual([])
  })

  it('com kit de risco, o checklist diz o que fazer e cita os 7 dias', () => {
    const items = beforePaying([], true)
    expect(items.some((item) => item.includes('site da loja'))).toBe(true)
    expect(items.some((item) => item.includes('7 dias'))).toBe(true)
  })

  it('explica o Windows 11 só quando o processador fica fora da lista', () => {
    const old = parseBuildConfig(kitFixture.picks[0]?.config)
    expect(windowsNote(old)).toMatch(/12\/10\/2027/)
    const modern = parseBuildConfig(recommendFixture.picks.at(-1)?.config)
    expect(windowsNote({ ...modern, cpu: { ...modern.cpu, notes: 'Processador recente.' }, kit: null })).toBeNull()
  })

  it('o link do WhatsApp leva o total e o link com UTM, nada mais', () => {
    const href = new URL(whatsappHref('O melhor PC até R$ 2.000', 190_000, 'https://montae.site/montar/lista?pecas=a,b'))
    expect(href.origin).toBe('https://wa.me')
    const text = href.searchParams.get('text')!
    expect(text.split('\n')).toHaveLength(3)
    expect(text).toContain('utm_source=whatsapp')
  })
})
