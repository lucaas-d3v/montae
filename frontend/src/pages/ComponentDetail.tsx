import { Link, useParams } from 'react-router-dom'
import type { CatalogResponse, ComponentOut } from '../api/dto'
import { Alert } from '../components/ui/Alert'
import { Badge } from '../components/ui/Badge'
import { ButtonLink } from '../components/ui/Button'
import { EmptyState } from '../components/ui/EmptyState'
import { ExternalLink } from '../components/ui/ExternalLink'
import { BenchAction } from '../features/build/BenchAction'
import { useCatalogIndex } from '../features/catalog/catalogStore'
import { CatalogGate } from '../features/catalog/CatalogGate'
import { ComponentImage } from '../features/catalog/ComponentImage'
import { OfferList } from '../features/catalog/OfferList'
import { SpecList } from '../features/catalog/SpecList'
import { formatDateBR } from '../lib/dates'
import { CATEGORY_LABELS, CATEGORY_PLURAL, PLATFORM_LABELS } from '../lib/labels'
import { useDocumentTitle } from '../lib/useDocumentTitle'
import styles from './ComponentDetail.module.css'

function Detail({ component, data }: { component: ComponentOut; data: CatalogResponse }) {
  return (
    <article className={styles.detail}>
      <nav aria-label="Trilha" className={styles.trail}>
        <Link to="/catalogo">Catálogo</Link>
        <span aria-hidden="true"> / </span>
        <Link to={`/catalogo?tipo=${component.component_type}`}>{CATEGORY_PLURAL[component.component_type]}</Link>
      </nav>

      <header className={styles.header}>
        <ComponentImage type={component.component_type} size={96} />
        <div className={styles.titleBlock}>
          <h1 className={styles.title}>{component.name}</h1>
          <div className="row">
            <Badge>{CATEGORY_LABELS[component.component_type]}</Badge>
            {component.brand ? <Badge>{component.brand}</Badge> : null}
            {component.socket ? <Badge>{component.socket}</Badge> : null}
            <Badge>{PLATFORM_LABELS[component.platform]}</Badge>
          </div>
          <div className={styles.action}>
            <BenchAction component={component} size="md" />
          </div>
        </div>
      </header>

      {component.spec_conflicts.length > 0 ? (
        <Alert tone="warning" live="none" title="Conflito de especificação registrado">
          <ul className={styles.conflicts}>
            {component.spec_conflicts.map((conflict) => (
              <li key={conflict}>{conflict}</li>
            ))}
          </ul>
          <p>O motor não recomenda configurações com esta peça, mas você pode colocá-la na bancada.</p>
        </Alert>
      ) : null}

      <div className={styles.columns}>
        <section aria-labelledby="titulo-ofertas" className={styles.offers}>
          <h2 id="titulo-ofertas" className={styles.sectionTitle}>
            Ofertas registradas
          </h2>
          <OfferList offers={component.prices} maxAgeDays={data.catalog.max_price_age_days} />
        </section>

        <section aria-labelledby="titulo-specs" className={styles.specs}>
          <h2 id="titulo-specs" className={styles.sectionTitle}>
            Especificações
          </h2>
          <SpecList specs={component.specs} />
        </section>
      </div>

      {component.notes ? (
        <section aria-labelledby="titulo-notas">
          <h2 id="titulo-notas" className={styles.sectionTitle}>
            Observações técnicas
          </h2>
          <p className={styles.notes}>{component.notes}</p>
        </section>
      ) : null}

      <section aria-labelledby="titulo-imagem">
        <h2 id="titulo-imagem" className={styles.sectionTitle}>
          Imagem
        </h2>
        <p className={styles.notes}>A ilustração é da categoria, não do produto. A foto não é exibida enquanto não houver autorização de uso.</p>
        <p className={styles.notes}>
          {component.image_source_url ? (
            <>
              Origem registrada: <ExternalLink href={component.image_source_url}>página de origem</ExternalLink>.{' '}
            </>
          ) : (
            'Sem página de origem registrada. '
          )}
          {component.image_verified_at ? `Verificada em ${formatDateBR(component.image_verified_at)}.` : 'Sem data de verificação.'}
        </p>
      </section>
    </article>
  )
}

export function Component() {
  const { id } = useParams()
  const index = useCatalogIndex()
  const known = id ? index.get(id) : undefined
  useDocumentTitle(known?.name ?? 'Componente')
  return (
    <>
      {known ? null : <h1 className="sr-only">Detalhes do componente</h1>}
      <CatalogGate>
      {(data, byId) => {
        const component = id ? byId.get(id) : undefined
        if (!component) {
          return (
            <EmptyState
              icon="search"
              title="Componente não encontrado"
              description="Este identificador não existe no catálogo atual. Ele pode ter saído do catálogo ou o link pode estar incompleto."
              actions={<ButtonLink to="/catalogo">Ver o catálogo</ButtonLink>}
            />
          )
        }
        return <Detail component={component} data={data} />
      }}
      </CatalogGate>
    </>
  )
}
