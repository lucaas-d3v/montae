import { afterEach, describe, expect, it, vi } from 'vitest'
import { goatcounterUrl, hitUrl } from './goatcounter'

const BASE = 'https://montae.goatcounter.com/count'

async function load(code: string) {
  vi.resetModules()
  vi.stubEnv('VITE_GOATCOUNTER', code)
  const sent: URL[] = []
  vi.stubGlobal('Image', class {
    set src(value: string) {
      sent.push(new URL(value))
    }
  })
  return { sent, ...(await import('./analytics')) }
}

afterEach(() => {
  vi.unstubAllEnvs()
  vi.unstubAllGlobals()
  vi.restoreAllMocks()
  document.body.innerHTML = ''
})

describe('endereço de contagem', () => {
  it('sem código não há contagem, e código inválido falha o build', () => {
    expect(goatcounterUrl(undefined)).toBeNull()
    expect(goatcounterUrl(' ')).toBeNull()
    expect(goatcounterUrl('montae')).toBe(BASE)
    for (const code of ['https://montae.goatcounter.com', 'montae.evil.com/', 'Montae']) expect(() => goatcounterUrl(code)).toThrow(/VITE_GOATCOUNTER/)
  })

  it('leva a campanha e o domínio de origem, e deixa orçamento e peças de fora', () => {
    const url = new URL(hitUrl(BASE, { path: '/montar/orcamento', search: '?orcamento=300000&pecas=cpu-x&utm_source=tiktok&utm_campaign=pc-1700', referrer: 'https://www.google.com/search?q=pc+barato', origin: 'https://montae.test' }))
    expect(url.searchParams.get('p')).toBe('/montar/orcamento')
    expect(url.searchParams.get('q')).toBe('utm_source=tiktok&utm_campaign=pc-1700')
    expect(url.searchParams.get('r')).toBe('https://www.google.com')
    expect(url.href).not.toMatch(/300000|cpu-x|barato/)
  })

  it('não manda o próprio site como origem', () => {
    expect(hitUrl(BASE, { path: '/', referrer: 'https://montae.test/catalogo', origin: 'https://montae.test' })).toBe(`${BASE}?p=%2F`)
  })
})

describe('contagem no site', () => {
  it('desligada, não faz nenhum pedido', async () => {
    const { sent, countView, countEvent, COUNTS_VISITS } = await load('')
    countView('/', '')
    countEvent('montagem')
    expect(COUNTS_VISITS).toBe(false)
    expect(sent).toEqual([])
  })

  it('a campanha vale só para a primeira página', async () => {
    const { sent, countView } = await load('montae')
    countView('/', '?utm_source=tiktok')
    countView('/catalogo', '?utm_source=tiktok')
    expect(sent.map((url) => [url.searchParams.get('p'), url.searchParams.get('q')])).toEqual([['/', 'utm_source=tiktok'], ['/catalogo', null]])
  })

  it('respeita quem pede para não ser rastreado', async () => {
    const { sent, countView } = await load('montae')
    vi.stubGlobal('navigator', { doNotTrack: '1' })
    countView('/', '')
    expect(sent).toEqual([])
  })

  it('conta só os cliques que vão para uma loja, inclusive com a API em outra origem', async () => {
    const { sent, countStoreClicks } = await load('montae')
    document.body.innerHTML = '<a href="https://api.test/r/x"><span>Loja</span></a><a href="/catalogo/x">Peça</a><p>Texto</p>'
    document.addEventListener('click', countStoreClicks)
    for (const selector of ['span', 'a[href^="/catalogo"]', 'p']) document.querySelector(selector)!.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true }))
    document.removeEventListener('click', countStoreClicks)
    expect(sent).toHaveLength(1)
    expect(sent[0]?.searchParams.get('p')).toBe('ir-para-loja')
    expect(sent[0]?.searchParams.get('e')).toBe('true')
  })

  it('conta à parte quem vai procurar a peça em outra loja', async () => {
    const { sent, countStoreClicks } = await load('montae')
    document.body.innerHTML = '<a href="https://www.amazon.com.br/s?k=x&tag=montae-20">Amazon</a>'
    document.addEventListener('click', countStoreClicks)
    document.querySelector('a')!.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true }))
    document.removeEventListener('click', countStoreClicks)
    expect(sent.map((url) => url.searchParams.get('p'))).toEqual(['procurar-na-loja'])
  })
})
