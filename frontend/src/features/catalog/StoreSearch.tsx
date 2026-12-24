import { ExternalLink } from '../../components/ui/ExternalLink'
import { searchStores, type SearchItem, type SearchStore } from '../../lib/storeSearch'
import styles from './StoreSearch.module.css'

/** Uma linha por item, com a busca dele em cada loja. Sem código de afiliado cadastrado, não aparece nada. */
export function StoreSearch({ items, stores = searchStores() }: { items: readonly SearchItem[]; stores?: readonly SearchStore[] }) {
  if (stores.length === 0 || items.length === 0) return null
  return (
    <ul className={styles.list}>
      {items.map(({ label, query }) => (
        <li key={query} className={styles.item}>
          <span>{label}</span>
          <span className={styles.links}>
            {stores.map((store) => (
              <ExternalLink key={store.name} href={store.href(query)} sponsored aria-label={`Procurar ${label} na ${store.name}`}>
                {store.name}
              </ExternalLink>
            ))}
          </span>
        </li>
      ))}
    </ul>
  )
}
