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

  it('a montagem conta a faixa, o modo e o uso, nunca o valor digitado', async () => {
    const { sent, countEvent, mountDetail } = await load('montae')
    countEvent('montagem', mountDetail(123_456, { safe: false, work: false }))
    countEvent('montagem', mountDetail(150_000, { safe: true, work: true }))
    countEvent('montagem-sem-resultado', mountDetail(900_000, { safe: false, work: false }))
    expect(sent.map((url) => url.searchParams.get('p'))).toEqual(['montagem/ate-1500/economico/jogos', 'montagem/ate-1500/seguro/trabalho', 'montagem-sem-resultado/acima-de-8000/economico/jogos'])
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

  it('conta à parte quem vai procurar a peça em outra loja, com o nome da loja', async () => {
    const { sent, countStoreClicks } = await load('montae')
    document.body.innerHTML = '<a href="https://www.amazon.com.br/s?k=x&tag=montae-20">Amazon</a><a href="https://s.shopee.com.br/an_redir?sub_id=montae">Shopee</a>'
    document.addEventListener('click', countStoreClicks)
    for (const link of document.querySelectorAll('a')) link.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true }))
    document.removeEventListener('click', countStoreClicks)
    expect(sent.map((url) => url.searchParams.get('p'))).toEqual(['procurar-na-loja/amazon', 'procurar-na-loja/shopee'])
  })
})

describe('saída medida por tela', () => {
  it('leva loja, tela, categoria e posição, do link ou de um elemento acima dele', async () => {
    const { sent, exitAttributes, listenStoreExits } = await load('montae')
    const row = exitAttributes({ tela: 'folha', categoria: 'gpu', posicao: 3 })
    expect(row).toEqual({ 'data-tela': 'folha', 'data-categoria': 'gpu', 'data-posicao': '3' })
    expect(exitAttributes({ tela: 'peca' })).toEqual({ 'data-tela': 'peca' })
    const attrs = (record: object) => Object.entries(record).map(([name, value]) => `${name}="${String(value)}"`).join(' ')
    document.body.innerHTML = `<ul><li ${attrs(row)}><a href="https://www.amazon.com.br/s?k=x">Buscar na Amazon</a><a href="https://api.test/r/1" ${attrs(exitAttributes({ tela: 'folha', loja: 'KaBuM!' }))}>visto na KaBuM!</a></li></ul>`
    const stop = listenStoreExits()
    for (const link of document.querySelectorAll('a')) link.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true }))
    stop()
    document.querySelector('a')!.dispatchEvent(new MouseEvent('click', { bubbles: true, cancelable: true }))
    expect(sent.map((url) => url.searchParams.get('p'))).toEqual(['procurar-na-loja/amazon/folha/gpu/3', 'ir-para-loja/kabum/folha/gpu/3'])
  })

  it('conta o clique do meio (nova aba), mas não o botão direito', async () => {
    const { sent, listenStoreExits } = await load('montae')
    document.body.innerHTML = '<a href="https://www.amazon.com.br/s?k=x" data-tela="peca">Buscar na Amazon</a>'
    const stop = listenStoreExits()
    const link = document.querySelector('a')!
    link.dispatchEvent(new MouseEvent('auxclick', { bubbles: true, cancelable: true, button: 1 }))
    link.dispatchEvent(new MouseEvent('auxclick', { bubbles: true, cancelable: true, button: 2 }))
    stop()
    expect(sent.map((url) => url.searchParams.get('p'))).toEqual(['procurar-na-loja/amazon/peca'])
  })

  it('só aceita valores das listas fixas: nem orçamento nem nome de peça vão no evento', async () => {
    const { exitEvent } = await load('montae')
    document.body.innerHTML = `
      <a id="a" href="https://www.amazon.com.br/s?k=Ryzen" data-tela="orcamento-300000" data-categoria="Ryzen 5 5500" data-posicao="300000">x</a>
      <a id="b" href="https://api.test/r/1" data-loja="Fulano da Silva 123.456.789-00 de São Paulo" data-posicao="0">x</a>
      <a id="c" href="https://api.test/r/1" data-tela="lista" data-posicao="2">x</a>
      <a id="d" href="/catalogo/x" data-tela="folha">x</a>`
    const event = (id: string) => exitEvent(document.getElementById(id) as HTMLAnchorElement)
    expect(event('a')).toBe('procurar-na-loja/amazon')
    expect(event('b')).toBe('ir-para-loja/outra')
    expect(event('c')).toBe('ir-para-loja/-/lista/-/2')
    expect(event('d')).toBeNull()
    for (const id of ['a', 'b', 'c']) expect(event(id)).not.toMatch(/300000|ryzen|\d{3}\.\d{3}|silva/i)
  })
})
