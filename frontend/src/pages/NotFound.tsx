import { ButtonLink } from '../components/ui/Button'
import { EmptyState } from '../components/ui/EmptyState'
import { useDocumentTitle } from '../lib/useDocumentTitle'

export function Component() {
  useDocumentTitle('Página não encontrada')
  return (
    <div className="container page">
      <h1 className="sr-only">Página não encontrada</h1>
      <EmptyState
        icon="search"
        title="Esta página não existe"
        description="O endereço pode estar incompleto ou a página pode ter mudado de lugar. Sua bancada continua guardada nesta sessão."
        actions={
          <>
            <ButtonLink to="/" variant="primary">
              Ir para o início
            </ButtonLink>
            <ButtonLink to="/catalogo">Ver o catálogo</ButtonLink>
          </>
        }
      />
    </div>
  )
}
