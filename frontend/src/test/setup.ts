import { cleanup } from '@testing-library/react'
import { afterEach } from 'vitest'

// jsdom não implementa estas APIs de layout; os testes não dependem de rolagem real.
window.scrollTo = () => undefined

afterEach(() => {
  cleanup()
  window.sessionStorage.clear()
})
