import { describe, expect, it } from 'vitest'
import { ACCESSORY_LIST, accessoriesPage } from '../guides/accessories.ts'
import { searchStores } from '../src/lib/storeSearch.ts'

describe('guia do que falta além das peças', () => {
  const page = new DOMParser().parseFromString(accessoriesPage.body(''), 'text/html')

  it('cada busca abre as lojas com o código de afiliado, sem mostrar preço de produto', () => {
    const links = [...page.querySelectorAll<HTMLAnchorElement>('a[rel="sponsored noopener"]')].map((link) => link.getAttribute('href'))
    expect(links).toEqual(ACCESSORY_LIST.flatMap((item) => item.searches.flatMap(([, query]) => searchStores().map((store) => store.href(query)))))
    expect(links.length).toBeGreaterThan(0)
    expect(page.body.textContent).not.toMatch(/R\$ [\d.]+,\d{2}/)
  })

  it('todo item diz quando dá para não comprar e o texto do afiliado aparece', () => {
    expect(page.querySelectorAll('h2')).toHaveLength(ACCESSORY_LIST.length + 1)
    expect(page.body.textContent?.match(/Dá para esperar\?/g)).toHaveLength(ACCESSORY_LIST.length)
    expect(page.body.textContent).toContain('Como associado da Amazon')
  })
})
