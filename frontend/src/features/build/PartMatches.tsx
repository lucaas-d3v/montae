import { Link } from 'react-router-dom'
import type { ComponentOut, ComponentType } from '../../api/dto'
import { formatBRL } from '../../lib/money'
import { comparablePriceCents } from '../catalog/price'
import { usePartOptions } from './usePartOptions'
import styles from './PartMatches.module.css'

const SHOWN = 6

/** A pergunta que cada tipo de peça levanta, e a categoria que responde. */
const PARTNER: Partial<Record<ComponentType, { type: ComponentType; title: string; none: string }>> = {
  cpu: { type: 'motherboard', title: 'Placas-mãe que servem', none: 'Nenhuma placa-mãe do catálogo tem suporte confirmado a este processador.' },
  motherboard: { type: 'cpu', title: 'Processadores que servem', none: 'Nenhum processador do catálogo tem suporte confirmado nesta placa-mãe.' },
  ram: { type: 'motherboard', title: 'Placas-mãe que servem', none: 'Nenhuma placa-mãe do catálogo tem suporte confirmado a esta memória.' },
  gpu: { type: 'case', title: 'Gabinetes em que cabe', none: 'Não deu para confirmar em que gabinetes ela cabe: falta o comprimento da placa ou o limite do gabinete.' },
  case: { type: 'gpu', title: 'Placas de vídeo que cabem', none: 'Nenhuma placa de vídeo do catálogo tem o comprimento conferido para este gabinete.' },
  cooler: { type: 'cpu', title: 'Processadores que servem', none: 'Nenhum processador do catálogo tem encaixe confirmado neste cooler.' },
}

function byPrice(left: ComponentOut, right: ComponentOut): number {
  return (comparablePriceCents(left) ?? Infinity) - (comparablePriceCents(right) ?? Infinity) || left.short_name.localeCompare(right.short_name, 'pt-BR')
}

/** Peças do catálogo com par confirmado pelo motor, da mais barata para a mais cara. */
export function PartMatches({ component, catalogById }: { component: ComponentOut; catalogById: ReadonlyMap<string, ComponentOut> }) {
  const partner = PARTNER[component.component_type]
  const options = usePartOptions([component.id], partner?.type ?? 'cpu', partner !== undefined)
  // Sem resposta do motor, a seção não aparece: nada é afirmado sobre as peças.
  if (!partner || !options) return null
  const matches = [...options.values()]
    .flatMap((option) => (option.fit === 'confirmed' ? (catalogById.get(option.component_id) ?? []) : []))
    .sort(byPrice)
  return (
    <section aria-labelledby="titulo-pares">
      <h2 id="titulo-pares" className={styles.title}>
        {partner.title}
      </h2>
      {matches.length === 0 ? (
        <p className={styles.none}>{partner.none}</p>
      ) : (
        <ul className={styles.list}>
          {matches.slice(0, SHOWN).map((match) => {
            const cents = comparablePriceCents(match)
            return (
              <li key={match.id}>
                <Link to={`/catalogo/${encodeURIComponent(match.id)}`}>{match.short_name}</Link>
                <span className="num">{cents === null ? 'Sem preço' : match.price_in_stock === false ? 'Esgotado' : formatBRL(cents)}</span>
              </li>
            )
          })}
        </ul>
      )}
      {matches.length > SHOWN ? <p className={styles.none}>E mais {matches.length - SHOWN} no catálogo.</p> : null}
    </section>
  )
}
