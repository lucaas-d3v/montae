import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { useSearchParams } from 'react-router-dom'
import type { CatalogResponse, ComponentOut, ComponentType, PartOption } from '../../api/dto'
import { Controls } from '../../components/Kept'
import { Button } from '../../components/ui/Button'
import { EmptyState } from '../../components/ui/EmptyState'
import { Tabs, type TabItem } from '../../components/ui/Tabs'
import { tabIds } from '../../components/ui/tabIds'
import { CATEGORY_PLURAL } from '../../lib/labels'
import { entryTitle } from '../../lib/entry'
import { SLOT_ORDER } from '../../lib/ids'
import { searchStores, storeNames } from '../../lib/storeSearch'
import { readInt, withParams } from '../../lib/url'
import { CatalogFilters } from './CatalogFilters'
import { ComponentCard } from './ComponentCard'
import { FILTER_PARAMS, activeFilterCount, applyCatalogQuery, readCatalogQuery, type CatalogCategory } from './filters'
import styles from './CatalogBrowser.module.css'

interface CatalogBrowserProps {
  data: CatalogResponse
  /** Com `all`, a aba "Todos" aparece; o fluxo por peças trabalha sempre com um slot. */
  includeAll?: boolean
  /** Ação de cada componente (adicionar à bancada, por exemplo). */
  renderAction?: (component: ComponentOut) => ReactNode
  tabsLabel?: string
  /** Como cada peça da categoria aberta combina com a bancada; `null` sem resposta. */
  fits?: ReadonlyMap<string, PartOption> | null
}

const CATEGORY_ORDER: readonly ComponentType[] = [...SLOT_ORDER, 'other']

const PAGE_STEP = 12
/** `?servem=1` esconde as peças que não servem na bancada. */
const FIT_PARAM = 'servem'
/** Quantas peças a lista mostra. Fica na URL para voltar de uma peça sem perder o lugar. */
const SHOWN_PARAM = 'mostrar'

let openedBefore = false

/** Abas, busca, filtros e lista, com todo o estado na URL. */
export function CatalogBrowser({ data, includeAll = true, renderAction, tabsLabel = 'Categorias de componentes', fits = null }: CatalogBrowserProps) {
  const [params, setParams] = useSearchParams()

  const presentTypes = useMemo(() => {
    const counts = new Map<ComponentType, number>()
    for (const component of data.components) counts.set(component.component_type, (counts.get(component.component_type) ?? 0) + 1)
    return CATEGORY_ORDER.filter((type) => counts.has(type)).map((type) => ({ type, count: counts.get(type) ?? 0 }))
  }, [data.components])

  const allowed: CatalogCategory[] = useMemo(
    () => [...(includeAll ? (['all'] as const) : []), ...presentTypes.map((entry) => entry.type)],
    [includeAll, presentTypes],
  )

  const query = readCatalogQuery(params, allowed)
  const matches = useMemo(() => applyCatalogQuery(data.components, query), [data.components, query])
  const onlyFitting = params.get(FIT_PARAM) === '1'
  // O que não serve vai para o fim, na mesma ordem escolhida; escondido, só se a pessoa pedir.
  const [fitting, unfit] = useMemo(() => {
    const isUnfit = (component: ComponentOut) => fits?.get(component.id)?.fit === 'incompatible'
    return [matches.filter((component) => !isUnfit(component)), matches.filter(isUnfit)]
  }, [matches, fits])
  const results = onlyFitting ? fitting : [...fitting, ...unfit]
  const inCategory = useMemo(
    () => (query.category === 'all' ? data.components : data.components.filter((component) => component.component_type === query.category)),
    [data.components, query.category],
  )
  const activeCount = activeFilterCount(query)
  const stores = searchStores()
  const ready = results.filter((component) => component.build_status === 'ready').length
  // O HTML do build traz todas as peças. Quem já rolou por elas enquanto a API acordava não perde o lugar. Só vale na
  // chegada: quem volta de uma peça ainda pode estar com a rolagem da outra página.
  const [least] = useState(() => (import.meta.env.SSR || (!openedBefore && entryTitle() !== null && window.scrollY > window.innerHeight) ? data.components.length : PAGE_STEP))
  useEffect(() => {
    openedBefore = true
  }, [])
  const shown = Math.max(least, readInt(params, SHOWN_PARAM) ?? PAGE_STEP)

  // O botão some quando a lista acaba; o foco segue para a primeira peça nova em vez de se perder.
  const listRef = useRef<HTMLUListElement>(null)
  const focusRow = useRef<number | null>(null)
  useEffect(() => {
    if (focusRow.current === null) return
    listRef.current?.children[focusRow.current]?.querySelector('a')?.focus({ preventScroll: true })
    focusRow.current = null
  }, [shown])

  const tabs: Array<TabItem<CatalogCategory>> = [
    ...(includeAll ? [{ id: 'all' as const, label: 'Todos', count: data.components.length }] : []),
    ...presentTypes.map((entry) => ({ id: entry.type, label: CATEGORY_PLURAL[entry.type], count: entry.count })),
  ]

  // Outra busca, filtro ou ordem é outra lista: volta às primeiras peças.
  const update = (updates: Parameters<typeof withParams>[1]) => {
    setParams((current) => withParams(current, { ...updates, [SHOWN_PARAM]: null }), { replace: true })
  }
  const showMore = () => {
    focusRow.current = shown
    setParams((current) => withParams(current, { [SHOWN_PARAM]: shown + PAGE_STEP }), { replace: true, preventScrollReset: true })
  }
  const clearFilters: Record<string, null> = { q: null, preco: null, [SHOWN_PARAM]: null }
  for (const param of FILTER_PARAMS) clearFilters[param] = null

  const ids = tabIds('catalogo', query.category)

  return (
    <div>
      <Controls>
        <Tabs
          label={tabsLabel}
          idPrefix="catalogo"
          items={tabs}
          value={query.category}
          onChange={(id) => setParams((current) => withParams(current, { ...clearFilters, tipo: id === 'all' ? null : id }))}
        />
      </Controls>
      <div role="tabpanel" id={ids.panel} aria-labelledby={ids.tab}>
        <Controls>
          <CatalogFilters
            query={query}
            components={inCategory}
            activeCount={activeCount}
            onSearch={(value) => update({ q: value })}
            onFacet={(param, value) => update({ [param]: value })}
            onPrice={(value) => update({ preco: value })}
            onSort={(value) => update({ ordem: value })}
            onClear={() => update(clearFilters)}
          />
        </Controls>
        <h2 className="sr-only">Componentes</h2>
        <p className={styles.count} role="status">
          <span className="num">{results.length}</span> {results.length === 1 ? 'peça encontrada' : 'peças encontradas'}
          {ready > 0 && ready < results.length ? (
            <>
              , <span className="num">{ready}</span> {ready === 1 ? 'entra' : 'entram'} num PC conferido
            </>
          ) : null}
        </p>
        {stores.length > 0 && results.length > 0 ? <p className={styles.storesNote}>Os links da {storeNames(stores)} abrem a busca da peça e podem render comissão.</p> : null}
        {unfit.length > 0 ? (
          <Button size="sm" className={styles.unfit} onClick={() => update({ [FIT_PARAM]: onlyFitting ? null : 1 })}>
            {onlyFitting ? 'Mostrar' : 'Esconder'} {unfit.length} que não {unfit.length === 1 ? 'serve' : 'servem'}
          </Button>
        ) : null}
        {results.length === 0 ? (
          <EmptyState
            icon="search"
            title="Nenhum componente com esses filtros"
            description="Remova um filtro ou mude o termo de busca para ver mais resultados."
            actions={<Button onClick={() => update(clearFilters)}>Limpar filtros</Button>}
          />
        ) : (
          <>
            <ul ref={listRef} className={styles.list}>
              {results.slice(0, shown).map((component) => (
                <li key={component.id}>
                  <ComponentCard component={component} action={renderAction?.(component)} fit={fits?.get(component.id)} />
                </li>
              ))}
            </ul>
            {results.length > shown ? (
              <div className={styles.more}>
                <p className="num">
                  Mostrando {shown} de {results.length}
                </p>
                <Button onClick={showMore}>Mostrar mais</Button>
              </div>
            ) : null}
          </>
        )}
      </div>
    </div>
  )
}
