import { render, screen } from '@testing-library/react'
import { describe, expect, it } from 'vitest'
import { searchNote, searchStores } from '../../lib/storeSearch'
import { StoreSearch } from './StoreSearch'

const items = [{ label: 'Ryzen 5 5500', query: 'Processador Ryzen 5 5500' }]

describe('Procurar em outras lojas', () => {
  it('mostra um link patrocinado por loja', () => {
    render(<StoreSearch items={items} stores={searchStores('montae-20', '18300000000')} />)
    const links = screen.getAllByRole('link')
    expect(links.map((link) => link.getAttribute('aria-label'))).toEqual(['Procurar Ryzen 5 5500 na Amazon', 'Procurar Ryzen 5 5500 na Shopee'])
    for (const link of links) expect(link.getAttribute('rel')).toContain('sponsored')
  })

  it('sem loja, não ocupa espaço', () => {
    const { container } = render(<StoreSearch items={items} stores={[]} />)
    expect(container.innerHTML).toBe('')
  })

  it('traz a frase que a Amazon exige só quando a Amazon aparece', () => {
    expect(searchNote(searchStores('montae-20', ''))).toContain('Como associado da Amazon, o Montaê recebe por compras qualificadas.')
    expect(searchNote(searchStores('', '18300000000'))).not.toContain('Amazon')
  })
})
