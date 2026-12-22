import type { ReactNode } from 'react'
import type { CatalogResponse, ComponentOut } from '../../api/dto'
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
        <CatalogSkeleton />
      </>
    )
  if (catalog.status === 'error') return <ApiErrorState failure={catalog.failure} onRetry={retryCatalog} />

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
                ? 'O backend está no ar, mas não encontrou o arquivo de catálogo. Sem ele não há componentes nem recomendações.'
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
  return <>{children(data, byId)}</>
}
