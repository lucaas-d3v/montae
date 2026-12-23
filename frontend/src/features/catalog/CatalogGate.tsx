import type { ReactNode } from 'react'
import type { CatalogResponse, ComponentOut } from '../../api/dto'
import { Keep, Kept } from '../../components/Kept'
import { ApiErrorState } from '../../components/ApiErrorState'
import { WakingNotice } from '../../components/WakingNotice'
import { Disclosure } from '../../components/ui/Disclosure'
import { EmptyState } from '../../components/ui/EmptyState'
import { Skeleton } from '../../components/ui/Skeleton'
import { CATALOG_STATE_LABELS } from '../../lib/labels'
import { retryCatalog, useCatalog } from './catalogStore'
import styles from './CatalogGate.module.css'

interface CatalogGateProps {
  children: (data: CatalogResponse, byId: ReadonlyMap<string, ComponentOut>) => ReactNode
}

export function CatalogSkeleton({ rows = 6 }: { rows?: number }) {
  return (
    <div aria-busy="true" aria-label="Carregando catálogo" role="status">
      {Array.from({ length: rows }, (_, index) => (
        <div key={index} className={styles.row}>
          <Skeleton width="55%" height="1.1em" />
          <Skeleton width="35%" height="0.9em" />
        </div>
      ))}
    </div>
  )
}

/** Resolve carregamento, erro e catálogo vazio/indisponível; o conteúdo só renderiza com dados. */
export function CatalogGate({ children }: CatalogGateProps) {
  const catalog = useCatalog()
  if (catalog.status === 'idle' || catalog.status === 'loading') return (
      <>
        <WakingNotice />
        <Kept name="catalogo" fallback={<CatalogSkeleton />} />
      </>
    )
  if (catalog.status === 'error') return (
      <>
        <ApiErrorState failure={catalog.failure} onRetry={retryCatalog} />
        <Kept name="catalogo" />
      </>
    )

  const { data, byId } = catalog
  if (data.catalog.state === 'unavailable' || data.catalog.state === 'empty') {
    const label = CATALOG_STATE_LABELS[data.catalog.state]
    const explanation = data.catalog.explanation ?? data.explanation
    return (
      <EmptyState
        icon={data.catalog.state === 'empty' ? 'info' : 'alert'}
        tone={data.catalog.state === 'unavailable' ? 'error' : 'neutral'}
        title={label.label}
        description={
          <>
            <p>
              {data.catalog.state === 'unavailable'
                ? 'O site está no ar, mas a lista de peças não carregou. Sem ela, não dá para montar nem recomendar PCs.'
                : 'O catálogo foi carregado, mas ainda não tem componentes publicados.'}
            </p>
            {explanation ? (
              <Disclosure summary="Detalhes técnicos">
                <p className="mono text-xs text-secondary">{explanation}</p>
              </Disclosure>
            ) : null}
          </>
        }
      />
    )
  }
  return <Keep name="catalogo">{children(data, byId)}</Keep>
}
