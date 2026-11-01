import { startTransition, useEffect, useMemo, useState, type ReactNode } from 'react'
import { useSearchParams } from 'react-router-dom'
import type { CatalogResponse, ComponentOut, ComponentType } from '../../api/dto'
import { Button } from '../../components/ui/Button'
import { EmptyState } from '../../components/ui/EmptyState'
import { Tabs, type TabItem } from '../../components/ui/Tabs'
import { tabIds } from '../../components/ui/tabIds'
import { CATEGORY_PLURAL } from '../../lib/labels'
import { SLOT_ORDER } from '../../lib/ids'
import { withParams } from '../../lib/url'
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
  now?: Date
}

const CATEGORY_ORDER: readonly ComponentType[] = [...SLOT_ORDER, 'other']

const ROW_BATCH = 24

/**
 * Listas longas entram em lotes: a primeira pintura fica leve e o resto chega em transições, sem
 * bloquear a interação. Não é virtualização: ao final, todas as linhas estão no documento.
 */
function useProgressiveRows(total: number): number {
  const [rows, setRows] = useState(ROW_BATCH)
  useEffect(() => {
    if (rows >= total) return
    const timer = setTimeout(() => startTransition(() => setRows((current) => current + ROW_BATCH)), 0)
    return () => clearTimeout(timer)
  }, [rows, total])
  return rows
}

/** Abas, busca, filtros e lista, com todo o estado na URL. */
export function CatalogBrowser({ data, includeAll = true, renderAction, tabsLabel = 'Categorias de componentes', now }: CatalogBrowserProps) {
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
  const results = useMemo(() => applyCatalogQuery(data.components, query), [data.components, query])
  const inCategory = useMemo(
    () => (query.category === 'all' ? data.components : data.components.filter((component) => component.component_type === query.category)),
    [data.components, query.category],
  )
  const activeCount = activeFilterCount(query)
  const visibleRows = useProgressiveRows(results.length)

  const tabs: Array<TabItem<CatalogCategory>> = [
    ...(includeAll ? [{ id: 'all' as const, label: 'Todos', count: data.components.length }] : []),
    ...presentTypes.map((entry) => ({ id: entry.type, label: CATEGORY_PLURAL[entry.type], count: entry.count })),
  ]

  const update = (updates: Parameters<typeof withParams>[1]) => {
    setParams((current) => withParams(current, updates), { replace: true })
  }
  const clearFilters: Record<string, null> = { q: null, preco: null }
  for (const param of FILTER_PARAMS) clearFilters[param] = null

  const ids = tabIds('catalogo', query.category)

  return (
    <div>
      <Tabs
        label={tabsLabel}
        idPrefix="catalogo"
        items={tabs}
        value={query.category}
        onChange={(id) => setParams((current) => withParams(current, { ...clearFilters, tipo: id === 'all' ? null : id }))}
      />
      <div role="tabpanel" id={ids.panel} aria-labelledby={ids.tab}>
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
        <h2 className="sr-only">Componentes</h2>
        <p className={styles.count} role="status">
          <span className="num">{results.length}</span> {results.length === 1 ? 'componente encontrado' : 'componentes encontrados'}
        </p>
        {results.length === 0 ? (
          <EmptyState
            icon="search"
            title="Nenhum componente com esses filtros"
            description="Remova um filtro ou mude o termo de busca para ver mais resultados."
            actions={<Button onClick={() => update(clearFilters)}>Limpar filtros</Button>}
          />
        ) : (
          <ul>
            {results.slice(0, visibleRows).map((component) => (
              <li key={component.id}>
                <ComponentCard component={component} maxAgeDays={data.catalog.max_price_age_days} action={renderAction?.(component)} now={now} />
              </li>
            ))}
          </ul>
        )}
      </div>
    </div>
  )
}
