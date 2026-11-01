import { useState } from 'react'
import type { ComponentOut } from '../../api/dto'
import { Button } from '../../components/ui/Button'
import { Field } from '../../components/ui/Field'
import { inputClass, selectClass } from '../../components/ui/fieldClasses'
import { Icon } from '../../components/ui/Icon'
import { FACETS, SORT_LABELS, SORT_OPTIONS, facetOptions, type CatalogQuery, type SortOption } from './filters'
import styles from './CatalogFilters.module.css'

interface CatalogFiltersProps {
  query: CatalogQuery
  /** Componentes da categoria atual, antes dos filtros, de onde saem as opções. */
  components: readonly ComponentOut[]
  activeCount: number
  onSearch: (value: string) => void
  onFacet: (param: string, value: string) => void
  onPrice: (value: string) => void
  onSort: (value: SortOption) => void
  onClear: () => void
}

export function CatalogFilters({ query, components, activeCount, onSearch, onFacet, onPrice, onSort, onClear }: CatalogFiltersProps) {
  const [open, setOpen] = useState(false)
  const facets = FACETS[query.category]
    .map((facet) => ({ facet, options: facetOptions(components, facet) }))
    .filter(({ options, facet }) => options.length >= 2 || Boolean(query.facets[facet.param]))

  return (
    <div className={styles.filters}>
      <div className={styles.top}>
        <Field label="Buscar" className={styles.search}>
          {({ id }) => (
            <div className={styles.searchBox}>
              <Icon name="search" size={16} className={styles.searchIcon} />
              <input
                id={id}
                type="search"
                className={`${inputClass} ${styles.searchInput}`}
                placeholder="Nome, marca, socket, especificação"
                value={query.search}
                onChange={(event) => onSearch(event.target.value)}
              />
            </div>
          )}
        </Field>
        <Field label="Ordenar por" className={styles.sort}>
          {({ id }) => (
            <select id={id} className={selectClass} value={query.sort} onChange={(event) => onSort(event.target.value as SortOption)}>
              {SORT_OPTIONS.map((option) => (
                <option key={option} value={option}>
                  {SORT_LABELS[option]}
                </option>
              ))}
            </select>
          )}
        </Field>
        <Button className={styles.toggle} aria-expanded={open} iconEnd="chevron-down" onClick={() => setOpen((value) => !value)}>
          Filtros{activeCount > 0 ? ` (${activeCount})` : ''}
        </Button>
      </div>
      <div className={`${styles.facets} ${open ? styles.open : ''}`}>
        {facets.map(({ facet, options }) => (
          <Field key={facet.param} label={facet.label}>
            {({ id }) => (
              <select id={id} className={selectClass} value={query.facets[facet.param] ?? ''} onChange={(event) => onFacet(facet.param, event.target.value)}>
                <option value="">Todos</option>
                {options.map((option) => (
                  <option key={option.value} value={option.value}>
                    {option.label} ({option.count})
                  </option>
                ))}
              </select>
            )}
          </Field>
        ))}
        <Field label="Preço registrado">
          {({ id }) => (
            <select id={id} className={selectClass} value={query.price} onChange={(event) => onPrice(event.target.value)}>
              <option value="">Todos</option>
              <option value="com">Com preço</option>
              <option value="sem">Sem preço</option>
            </select>
          )}
        </Field>
        {activeCount > 0 ? (
          <Button variant="ghost" className={styles.clear} icon="close" onClick={onClear}>
            Limpar filtros
          </Button>
        ) : null}
      </div>
    </div>
  )
}
