import { render, screen } from '@testing-library/react'
import userEvent from '@testing-library/user-event'
import { useState } from 'react'
import { MemoryRouter } from 'react-router-dom'
import { describe, expect, it, vi } from 'vitest'
import { COMPAT_LABELS, PSU_LABELS } from '../../lib/labels'
import { Alert } from './Alert'
import { Button, ButtonLink } from './Button'
import { Disclosure } from './Disclosure'
import { EmptyState } from './EmptyState'
import { ExternalLink } from './ExternalLink'
import { Field } from './Field'
import { MoneyInput } from './MoneyInput'
import { Pagination } from './Pagination'
import { StatusPill } from './StatusPill'
import { Tabs } from './Tabs'

describe('Button', () => {
  it('é type=button por padrão e dispara o clique', async () => {
    const onClick = vi.fn()
    render(<Button onClick={onClick}>Salvar</Button>)
    const button = screen.getByRole('button', { name: 'Salvar' })
    expect(button).toHaveProperty('type', 'button')
    await userEvent.click(button)
    expect(onClick).toHaveBeenCalledOnce()
  })

  it('não dispara quando desabilitado', async () => {
    const onClick = vi.fn()
    render(
      <Button disabled onClick={onClick}>
        Salvar
      </Button>,
    )
    await userEvent.click(screen.getByRole('button', { name: 'Salvar' }))
    expect(onClick).not.toHaveBeenCalled()
  })

  it('ButtonLink é um link de verdade', () => {
    render(
      <MemoryRouter>
        <ButtonLink to="/catalogo">Catálogo</ButtonLink>
      </MemoryRouter>,
    )
    expect(screen.getByRole('link', { name: 'Catálogo' }).getAttribute('href')).toBe('/catalogo')
  })
})

describe('MoneyInput', () => {
  function Controlled({ onChange }: { onChange?: (value: string) => void }) {
    const [value, setValue] = useState('')
    return (
      <MoneyInput
        aria-label="Valor"
        value={value}
        onChange={(next) => {
          setValue(next)
          onChange?.(next)
        }}
      />
    )
  }

  it('aceita digitação brasileira e abre teclado decimal', async () => {
    const onChange = vi.fn()
    render(<Controlled onChange={onChange} />)
    const input = screen.getByRole('textbox', { name: 'Valor' })
    expect(input.getAttribute('inputmode')).toBe('decimal')
    await userEvent.type(input, '3.000,00')
    expect(onChange).toHaveBeenLastCalledWith('3.000,00')
  })

  it('o prefixo R$ fica fora da árvore de acessibilidade', () => {
    render(<Controlled />)
    expect(screen.getByText('R$').getAttribute('aria-hidden')).toBe('true')
  })
})

describe('Field', () => {
  it('liga rótulo, dica e erro ao controle', () => {
    render(
      <Field label="Orçamento" hint="Em reais" error="Valor inválido">
        {({ id, describedBy, invalid }) => <input id={id} aria-describedby={describedBy} aria-invalid={invalid} />}
      </Field>,
    )
    const input = screen.getByLabelText('Orçamento')
    expect(input.getAttribute('aria-invalid')).toBe('true')
    const described = input.getAttribute('aria-describedby') ?? ''
    expect(described.split(' ')).toHaveLength(2)
    expect(screen.getByRole('alert').textContent).toBe('Valor inválido')
  })
})

describe('Tabs', () => {
  const items = [
    { id: 'a', label: 'Alfa', count: 3 },
    { id: 'b', label: 'Beta' },
    { id: 'c', label: 'Gama' },
  ] as const

  function Example() {
    const [value, setValue] = useState<'a' | 'b' | 'c'>('a')
    return <Tabs label="Categorias" idPrefix="t" items={items} value={value} onChange={setValue} />
  }

  it('segue o padrão WAI-ARIA, com um único item tabulável', () => {
    render(<Example />)
    expect(screen.getByRole('tablist', { name: 'Categorias' })).toBeTruthy()
    const tabs = screen.getAllByRole('tab')
    expect(tabs.map((tab) => tab.getAttribute('aria-selected'))).toEqual(['true', 'false', 'false'])
    expect(tabs.map((tab) => tab.tabIndex)).toEqual([0, -1, -1])
    expect(tabs[0]?.getAttribute('aria-controls')).toBe('t-panel-a')
  })

  it('navega por teclado', async () => {
    render(<Example />)
    await userEvent.tab()
    expect(document.activeElement).toBe(screen.getByRole('tab', { name: /Alfa/ }))
    await userEvent.keyboard('{ArrowRight}')
    expect(document.activeElement).toBe(screen.getByRole('tab', { name: 'Beta' }))
    expect(screen.getByRole('tab', { name: 'Beta' }).getAttribute('aria-selected')).toBe('true')
    await userEvent.keyboard('{End}')
    expect(screen.getByRole('tab', { name: 'Gama' }).getAttribute('aria-selected')).toBe('true')
    await userEvent.keyboard('{ArrowRight}')
    expect(screen.getByRole('tab', { name: /Alfa/ }).getAttribute('aria-selected')).toBe('true')
    await userEvent.keyboard('{ArrowLeft}')
    expect(screen.getByRole('tab', { name: 'Gama' }).getAttribute('aria-selected')).toBe('true')
    await userEvent.keyboard('{Home}')
    expect(screen.getByRole('tab', { name: /Alfa/ }).getAttribute('aria-selected')).toBe('true')
  })
})

describe('StatusPill', () => {
  it('traz o estado em texto e um ícone, nunca só cor', () => {
    const { container } = render(<StatusPill status={COMPAT_LABELS.unknown} />)
    expect(screen.getByText('Compatibilidade não confirmada')).toBeTruthy()
    expect(container.querySelector('svg')).toBeTruthy()
  })

  it('tem versão curta e prefixo', () => {
    render(<StatusPill status={PSU_LABELS.adequate_by_model} variant="short" prefix="Fonte" />)
    expect(screen.getByText('Adequada (estimativa)')).toBeTruthy()
    expect(screen.getByText(/Fonte:/)).toBeTruthy()
  })
})

describe('EmptyState', () => {
  it('explica e oferece ação', () => {
    render(<EmptyState title="Nada aqui" description="Tente outro filtro." actions={<button>Limpar</button>} />)
    expect(screen.getByRole('heading', { name: 'Nada aqui' })).toBeTruthy()
    expect(screen.getByText('Tente outro filtro.')).toBeTruthy()
    expect(screen.getByRole('button', { name: 'Limpar' })).toBeTruthy()
  })
})

describe('Alert', () => {
  it('usa o papel pedido', () => {
    const { rerender } = render(<Alert tone="error" live="alert" title="Falhou" />)
    expect(screen.getByRole('alert').textContent).toContain('Falhou')
    rerender(<Alert tone="info" title="Aviso" />)
    expect(screen.getByRole('status').textContent).toContain('Aviso')
    rerender(<Alert tone="warning" live="none" title="Fixo" />)
    expect(screen.queryByRole('status')).toBeNull()
    expect(screen.queryByRole('alert')).toBeNull()
  })
})

describe('ExternalLink', () => {
  it('oferta comercial: nova aba com rel sponsored e URL intacta', () => {
    const url = 'https://www.kabum.com.br/produto/998284/processador?x=1&y=2'
    render(
      <ExternalLink href={url} sponsored>
        Ver na loja
      </ExternalLink>,
    )
    const link = screen.getByRole('link', { name: /Ver na loja/ })
    expect(link.getAttribute('href')).toBe(url)
    expect(link.getAttribute('target')).toBe('_blank')
    expect(link.getAttribute('rel')).toBe('noopener noreferrer sponsored')
    expect(link.textContent).toContain('abre em nova aba')
  })

  it('referência técnica não é marcada como patrocinada', () => {
    render(<ExternalLink href="https://example.com">Fonte</ExternalLink>)
    expect(screen.getByRole('link', { name: /Fonte/ }).getAttribute('rel')).toBe('noopener noreferrer')
  })
})

describe('Disclosure', () => {
  it('expande e recolhe com aria-expanded', async () => {
    render(<Disclosure summary="Detalhes">Conteúdo</Disclosure>)
    const button = screen.getByRole('button', { name: 'Detalhes' })
    expect(button.getAttribute('aria-expanded')).toBe('false')
    expect(screen.queryByText('Conteúdo')).toBeNull()
    await userEvent.click(button)
    expect(button.getAttribute('aria-expanded')).toBe('true')
    expect(screen.getByText('Conteúdo')).toBeTruthy()
  })
})

describe('Pagination', () => {
  const info = { page: 2, page_size: 10, total: 25, total_pages: 3, has_next: true, next_page: 3 }

  it('navega e respeita os limites', async () => {
    const onPage = vi.fn()
    const { rerender } = render(<Pagination info={info} label="Páginas" onPage={onPage} />)
    expect(screen.getByText('Página 2 de 3')).toBeTruthy()
    await userEvent.click(screen.getByRole('button', { name: 'Próxima' }))
    expect(onPage).toHaveBeenLastCalledWith(3)
    await userEvent.click(screen.getByRole('button', { name: 'Anterior' }))
    expect(onPage).toHaveBeenLastCalledWith(1)
    rerender(<Pagination info={{ ...info, page: 3, has_next: false, next_page: null }} label="Páginas" onPage={onPage} />)
    expect(screen.getByRole('button', { name: 'Próxima' })).toHaveProperty('disabled', true)
  })

  it('some com uma página só', () => {
    const { container } = render(<Pagination info={{ ...info, page: 1, total_pages: 1 }} label="Páginas" onPage={() => undefined} />)
    expect(container.textContent).toBe('')
  })
})
