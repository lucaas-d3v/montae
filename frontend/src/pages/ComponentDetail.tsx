import { Link, useLocation, useParams } from 'react-router-dom'
import type { ComponentOut, KitOut } from '../api/dto'
import { Controls } from '../components/Kept'
import { Alert } from '../components/ui/Alert'
import { Badge } from '../components/ui/Badge'
import { ButtonLink } from '../components/ui/Button'
import { ExternalLink } from '../components/ui/ExternalLink'
import { EmptyState } from '../components/ui/EmptyState'
import { BenchAction } from '../features/build/BenchAction'
import { PartMatches } from '../features/build/PartMatches'
import { useCatalogIndex } from '../features/catalog/catalogStore'
import { CatalogGate } from '../features/catalog/CatalogGate'
import { ComponentImage } from '../features/catalog/ComponentImage'
import { OfferList } from '../features/catalog/OfferList'
import { RelatedLinks } from '../features/catalog/RelatedLinks'
import { SpecList } from '../features/catalog/SpecList'
import { keptHtml } from '../lib/entry'
import { UnconfirmedNote } from '../features/catalog/UnconfirmedNote'
import { CATEGORY_LABELS, CATEGORY_PLURAL, PLATFORM_LABELS } from '../lib/labels'
import { shopLinks } from '../lib/shopLinks'
import { searchNote, searchQuery, searchStores } from '../lib/storeSearch'
import { recommendPath } from '../lib/url'
import { useDocumentTitle } from '../lib/useDocumentTitle'
import styles from './ComponentDetail.module.css'

function Detail({ component, catalogById, kits }: { component: ComponentOut; catalogById: ReadonlyMap<string, ComponentOut>; kits: readonly KitOut[] }) {
  const query = searchQuery(component)
  const stores = searchStores()
  return (
    <article className={styles.detail}>
      <nav aria-label="Trilha" className={styles.trail}>
        <Link to="/catalogo">Catálogo</Link>
        <span aria-hidden="true"> / </span>
        <Link to={`/catalogo?tipo=${component.component_type}`}>{CATEGORY_PLURAL[component.component_type]}</Link>
      </nav>

      <header className={styles.header}>
        <ComponentImage component={component} size={96} />
        <div className={styles.titleBlock}>
          <h1 className={styles.title}>{component.short_name}</h1>
          {component.short_name !== component.name ? <p className="text-secondary text-sm">{component.name}</p> : null}
          <div className="row">
            <Badge>{CATEGORY_LABELS[component.component_type]}</Badge>
            {component.brand ? <Badge>{component.brand}</Badge> : null}
            {component.socket ? <Badge>{component.socket}</Badge> : null}
            {component.platform === 'unknown' ? null : <Badge>{PLATFORM_LABELS[component.platform]}</Badge>}
          </div>
          <UnconfirmedNote component={component} />
          <div className={styles.action}>
            <Controls>
              <BenchAction component={component} size="md" />
            </Controls>
            {component.build_status === 'ready' || component.build_status === 'kit_only' ? <ButtonLink to={recommendPath(null, [component.id])}>Montar um PC com esta peça</ButtonLink> : null}
          </div>
        </div>
      </header>

      {component.spec_conflicts.length > 0 ? (
        <Alert tone="warning" live="none" title="A loja publica dados que se contradizem">
          <ul className={styles.conflicts}>
            {component.spec_conflicts.map((conflict) => (
              <li key={conflict}>{conflict}</li>
            ))}
          </ul>
          <p>Esta peça não entra nas recomendações, mas você pode colocá-la na bancada.</p>
        </Alert>
      ) : null}

      <div className={styles.columns}>
        <section aria-labelledby="titulo-ofertas" className={styles.offers}>
          <h2 id="titulo-ofertas" className={styles.sectionTitle}>
            Onde comprar
          </h2>
          {query && stores.length > 0 ? (
            <div className={styles.search}>
              <div className="row">
                {shopLinks(query, component.prices, component.price_cents).map((shop) => (
                  <ExternalLink key={shop.store} href={shop.href} sponsored variant="button" aria-label={`${shop.label}: ${component.short_name}`}>
                    {shop.label}
                  </ExternalLink>
                ))}
              </div>
              <p className="text-secondary text-sm">{searchNote(stores)}</p>
              {component.prices.length > 0 ? <h3>Preços que vimos</h3> : null}
            </div>
          ) : null}
          {component.prices.length === 0 && kits.length > 0 ? <p>Só achamos esta peça à venda em kit.</p> : <OfferList offers={component.prices} />}
          {kits.map((kit) => (
            <div key={kit.id} className={styles.kit}>
              <h3>Kit: {kit.name}</h3>
              {kit.risks.length > 0 ? (
                <Alert tone="warning" live="none" title="Sai barato porque tem risco">
                  <ul className={styles.conflicts}>
                    {kit.risks.map((risk) => (
                      <li key={risk}>{risk}</li>
                    ))}
                  </ul>
                </Alert>
              ) : null}
              <OfferList offers={kit.prices} />
            </div>
          ))}
        </section>

        <section aria-labelledby="titulo-specs" className={styles.specs}>
          <h2 id="titulo-specs" className={styles.sectionTitle}>
            Especificações
          </h2>
          <SpecList specs={component.specs} />
          {component.included_cooler ? (
            <p className={styles.boxed}>
              O cooler {component.included_cooler.name} vem na caixa, segundo <ExternalLink href={component.included_cooler.source_url}>o anúncio</ExternalLink>. Não precisa comprar outro.
            </p>
          ) : null}
        </section>
      </div>

      <PartMatches component={component} catalogById={catalogById} />

      <RelatedLinks component={component} catalogById={catalogById} />

      {component.notes ? (
        <section aria-labelledby="titulo-notas">
          <h2 id="titulo-notas" className={styles.sectionTitle}>
            Observações técnicas
          </h2>
          <p className={styles.notes}>{component.notes}</p>
        </section>
      ) : null}

      <p className={styles.notes}>A ilustração mostra o tipo de peça, não o produto.</p>
    </article>
  )
}

export function Component() {
  const { id } = useParams()
  const index = useCatalogIndex()
  const { pathname } = useLocation()
  const known = id ? index.get(id) : undefined
  // Mapa vazio é catálogo ainda carregando ou fora do ar: não dá para dizer que a peça não existe.
  useDocumentTitle(known?.short_name ?? (index.size > 0 ? 'Peça não encontrada' : 'Componente'))
  return (
    <>
      {known || keptHtml('catalogo', pathname) !== null ? null : <h1 className="sr-only">Detalhes do componente</h1>}
      <CatalogGate>
      {(data, byId) => {
        const component = id ? byId.get(id) : undefined
        if (!component) {
          return (
            <EmptyState
              icon="search"
              title="Componente não encontrado"
              description="Este identificador não existe no catálogo atual. Ele pode ter saído do catálogo ou o link pode estar incompleto."
              actions={
                <>
                  <ButtonLink to="/catalogo" variant="primary">
                    Ver o catálogo
                  </ButtonLink>
                  <ButtonLink to="/montar/orcamento">Montar pelo meu valor</ButtonLink>
                </>
              }
            />
          )
        }
        return <Detail component={component} catalogById={byId} kits={data.kits.filter((kit) => component.kit_ids.includes(kit.id))} />
      }}
      </CatalogGate>
    </>
  )
}
