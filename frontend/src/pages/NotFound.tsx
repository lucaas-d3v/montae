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
        description={
          <>
            <p>O endereço pode estar incompleto ou a página pode ter mudado de lugar. Sua bancada continua guardada nesta sessão.</p>
            <p>
              {/* Os guias são páginas estáticas, fora do React Router. */}
              Se preferir ler antes: <a href="/pc-ate-3000-reais">PC até R$ 3.000</a> ou <a href="/como-montar-pc">como montar o PC</a>.
            </p>
          </>
        }
        actions={
          <>
            <ButtonLink to="/montar/orcamento" variant="primary">
              Montar pelo meu valor
            </ButtonLink>
            <ButtonLink to="/catalogo">Ver peças e preços</ButtonLink>
            <ButtonLink to="/">Ir para o início</ButtonLink>
          </>
        }
      />
    </div>
  )
}
