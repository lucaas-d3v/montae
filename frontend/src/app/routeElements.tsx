import { Navigate, useLocation } from 'react-router-dom'

/** Exibido só enquanto o módulo da primeira rota carrega; o fundo já vem do CSS global. */
export function AppLoading() {
  return <div role="status" aria-label="Carregando o Montaê" style={{ minHeight: '100vh' }} />
}

/** Rotas antigas continuam válidas e preservam a query string. */
export function RedirectKeepingSearch({ to }: { to: string }) {
  const { search } = useLocation()
  return <Navigate to={{ pathname: to, search }} replace />
}
