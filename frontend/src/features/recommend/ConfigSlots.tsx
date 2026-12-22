import { Link } from 'react-router-dom'
import type { BuildConfigOut, ComponentOut } from '../../api/dto'
import { Icon, type IconName } from '../../components/ui/Icon'
import { CATEGORY_LABELS } from '../../lib/labels'
import { formatMoney, importText } from '../catalog/price'
import { boxedCoolerName, configSlotRows } from './configHelpers'
import styles from './ConfigSlots.module.css'

interface ConfigSlotsProps {
  config: BuildConfigOut
  /** Catálogo em memória; os componentes de uma montagem vêm da API sem preço individual. */
  catalogById: ReadonlyMap<string, ComponentOut>
}

export function ConfigSlots({ config, catalogById }: ConfigSlotsProps) {
  return (
    <ul className={styles.grid} aria-label="Componentes da configuração">
      {configSlotRows(config).map((row) => (
        <li key={row.slot} className={styles.slot}>
          <Icon name={row.slot as IconName} size={18} className={styles.icon} />
          <div className={styles.body}>
            <p className={styles.label}>{CATEGORY_LABELS[row.slot]}</p>
            {row.components.length === 0 ? (
              <p className={styles.none}>{row.slot === 'cooler' ? `${boxedCoolerName(config) ?? 'Cooler'}: vem na caixa do processador.` : 'Sem placa: o processador tem vídeo integrado.'}</p>
            ) : (
              row.components.map((component) => {
                const entry = catalogById.get(component.id)
                const owned = config.owned_component_ids.includes(component.id)
                const { kit } = config
                if (kit?.component_ids.includes(component.id)) {
                  return (
                    <div key={component.id}>
                      <Link className={styles.name} to={`/catalogo/${encodeURIComponent(component.id)}`}>
                        {component.short_name}
                      </Link>
                      <p className={`${styles.price} num`}>{row.slot === 'cpu' ? `Kit: ${formatMoney(kit.offer.price_cents, kit.offer.currency)} · ${kit.offer.store}` : 'Vem no kit'}</p>
                    </div>
                  )
                }
                return (
                  <div key={component.id}>
                    <Link className={styles.name} to={`/catalogo/${encodeURIComponent(component.id)}`}>
                      {component.short_name}
                    </Link>
                    {owned ? (
                      <p className={`${styles.price} num`}>Você já tem</p>
                    ) : entry ? (
                      <p className={`${styles.price} num`}>
                        {entry.price_cents !== null && entry.price_currency ? (
                          <>
                            {formatMoney(entry.price_cents, entry.price_currency)}
                            {entry.import_tax_cents !== null ? ` · ${importText(entry.import_tax_cents, entry.price_currency)}` : ''}
                            {entry.price_store ? ` · ${entry.price_store}` : ''}
                          </>
                        ) : (
                          'Sem preço registrado.'
                        )}
                      </p>
                    ) : null}
                    {!owned && entry && entry.price_cents !== null && entry.price_in_stock === false ? <p className={styles.stock}>Indisponível na última verificação</p> : null}
                    {!owned && entry && entry.price_cents !== null && entry.price_in_stock === null ? <p className={styles.stock}>Estoque não informado</p> : null}
                  </div>
                )
              })
            )}
          </div>
        </li>
      ))}
    </ul>
  )
}
