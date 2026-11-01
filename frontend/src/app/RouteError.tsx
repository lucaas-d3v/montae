import { isRouteErrorResponse, useRouteError } from 'react-router-dom'
import { ButtonLink } from '../components/ui/Button'
import { EmptyState } from '../components/ui/EmptyState'

/** Falha ao carregar ou renderizar uma rota (por exemplo, módulo antigo após um deploy). */
export function RouteError() {
  const error = useRouteError()
  const notFound = isRouteErrorResponse(error) && error.status === 404
  return (
    <main id="conteudo" tabIndex={-1} className="container page">
      <EmptyState
        icon="alert"
        tone="error"
        title={notFound ? 'Página não encontrada' : 'Algo falhou ao abrir esta página'}
        description="Sua bancada está guardada nesta sessão. Recarregue a página ou volte ao início."
        actions={
          <>
            <a href={window.location.href}>Recarregar a página</a>
            <ButtonLink to="/">Voltar ao início</ButtonLink>
          </>
        }
      />
    </main>
  )
}
