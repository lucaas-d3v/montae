import { StrictMode } from 'react'
import { createRoot } from 'react-dom/client'
import { RouterProvider } from 'react-router-dom'
import { Providers } from './app/providers'
import { createAppRouter } from './app/router'
import { startAnalytics } from './lib/analytics'
import './styles/tokens.css'
import './styles/reset.css'
import './styles/base.css'

const root = document.getElementById('root')
if (!root) throw new Error('Elemento #root não encontrado')

startAnalytics()

createRoot(root).render(
  <StrictMode>
    <Providers>
      <RouterProvider router={createAppRouter()} />
    </Providers>
  </StrictMode>,
)
