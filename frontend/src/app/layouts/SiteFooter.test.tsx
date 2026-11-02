import { render, screen } from '@testing-library/react'
import { MemoryRouter } from 'react-router-dom'
import { afterEach, describe, expect, it, vi } from 'vitest'
import { jsonResponse, stubApi } from '../../test/helpers'
import { SiteFooter } from './SiteFooter'

function renderFooter() {
  render(
    <MemoryRouter>
      <SiteFooter />
    </MemoryRouter>,
  )
}

describe('estado do motor no rodapé', () => {
  afterEach(() => {
    vi.unstubAllGlobals()
  })

  it('mostra que o motor responde quando a saúde é ok', async () => {
    stubApi({ health: () => jsonResponse({ status: 'ok' }) })
    renderFooter()
    expect(await screen.findByText(/Motor de recomendação: respondendo/)).toBeTruthy()
  })

  it('continua mostrando que o motor responde com preços vencidos', async () => {
    stubApi({ health: () => jsonResponse({ status: 'degraded' }) })
    renderFooter()
    expect(await screen.findByText(/Motor de recomendação: respondendo/)).toBeTruthy()
  })

  it('não apresenta como saudável um backend sem catálogo', async () => {
    stubApi({ health: () => jsonResponse({ status: 'unavailable', catalog_state: 'unavailable' }, 503) })
    renderFooter()
    expect(await screen.findByText(/Motor de recomendação: sem resposta/)).toBeTruthy()
  })
})
