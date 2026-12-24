import { cleanup } from '@testing-library/react'
import { afterEach, beforeEach } from 'vitest'
import { retryPolicy } from '../api/client'

// jsdom não implementa estas APIs de layout; os testes não dependem de rolagem real.
window.scrollTo = () => undefined

// Sem espera: quem testa as novas tentativas liga as suas.
beforeEach(() => {
  retryPolicy.delaysMs = []
})

afterEach(() => {
  cleanup()
  window.sessionStorage.clear()
})
