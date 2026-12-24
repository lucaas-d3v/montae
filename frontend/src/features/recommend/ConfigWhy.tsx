import { Link } from 'react-router-dom'
import type { BuildConfigOut, ComponentOut, ReviewReasonOut } from '../../api/dto'
import { Badge } from '../../components/ui/Badge'
import { DefinitionList } from '../../components/ui/DefinitionList'
import { Disclosure } from '../../components/ui/Disclosure'
import { ExternalLink } from '../../components/ui/ExternalLink'
import { Icon } from '../../components/ui/Icon'
import { StatusPill } from '../../components/ui/StatusPill'
import { formatDateBR } from '../../lib/dates'
import { BASIS_LABELS, CATEGORY_LABELS, COMPAT_LABELS, FINANCIAL_LABELS, PSU_LABELS, checkText, reviewReasonLabel, ruleLabel } from '../../lib/labels'
import { offerHref } from '../../api/client'
import { searchQuery, searchStores } from '../../lib/storeSearch'
import { AFFILIATE_DISCLOSURE } from '../catalog/affiliate'
import { componentPrice, formatMoney, importText, pixText } from '../catalog/price'
import { provenanceInline } from '../catalog/provenance'
import { boxedCoolerName, configComponentIds } from './configHelpers'
import { configNotices } from './pickSummary'
import { plainPsuReason } from './psuReason'
import styles from './ConfigWhy.module.css'

type Index = ReadonlyMap<string, ComponentOut>

function ComponentName({ id, catalogById }: { id: string; catalogById: Index }) {
  const component = catalogById.get(id)
  if (!component) return <code>{id}</code>
  return (
    <>
      <Link to={`/catalogo/${encodeURIComponent(id)}`}>{component.short_name}</Link>
      <span className={`${styles.code} ${styles.id} mono`}>{id}</span>
    </>
  )
}

function ComponentNames({ ids, catalogById }: { ids: readonly string[]; catalogById: Index }) {
  return (
    <ul className={styles.names}>
      {ids.map((id) => (
        <li key={id}>
          <ComponentName id={id} catalogById={catalogById} />
        </li>
      ))}
    </ul>
  )
}

export function ReviewReasons({ reasons, catalogById }: { reasons: readonly ReviewReasonOut[]; catalogById: Index }) {
  return (
    <ul className={styles.reasons} aria-label="Motivos da revisão">
      {reasons.map((reason, index) => {
        const label = reviewReasonLabel(reason.code)
        return (
          <li key={`${reason.code}-${index}`} className={styles.reason}>
            <Badge tone={label.tone}>{label.title}</Badge>
            <p className={styles.reasonText}>{reason.message}</p>
            {reason.component_ids.length > 0 ? (
              <details className={styles.related}>
                <summary>Componentes relacionados</summary>
                <ComponentNames ids={reason.component_ids} catalogById={catalogById} />
              </details>
            ) : null}
          </li>
        )
      })}
    </ul>
  )
}

function availabilityText(config: BuildConfigOut): string {
  if (config.unavailable_component_ids.length > 0) return 'Há oferta indisponível na última observação'
  if (config.availability_unknown_component_ids.length > 0) return 'Há oferta sem informação de estoque'
  return 'Ofertas disponíveis na última observação'
}

/** Critérios do contrato lidos dos campos da resposta; quem decide a recomendação é o motor. */
function CriteriaList({ config }: { config: BuildConfigOut }) {
  const criteria = [
    { ok: config.compatibility === 'confirmed', text: COMPAT_LABELS[config.compatibility].label },
    { ok: config.psu_adequacy === 'adequate_by_model' || config.psu_adequacy === 'confirmed', text: PSU_LABELS[config.psu_adequacy].label },
    { ok: config.financial_status === 'within_budget', text: FINANCIAL_LABELS[config.financial_status].label },
    {
      ok: config.stale_price_component_ids.length === 0,
      text:
        config.stale_price_component_ids.length > 0
          ? 'Há preço desatualizado'
          : config.price_notice ?? 'Preços dentro da janela de validade',
    },
    { ok: config.unavailable_component_ids.length === 0 && config.availability_unknown_component_ids.length === 0, text: availabilityText(config) },
    {
      ok: config.missing_price_component_ids.length === 0 && config.incomparable_price_component_ids.length === 0,
      text:
        config.missing_price_component_ids.length === 0
          ? config.owned_component_ids.length > 0
            ? 'As peças que você vai comprar têm preço em BRL'
            : 'Todas as peças têm preço em BRL'
          : 'Falta preço em BRL para alguma peça',
    },
    { ok: config.spec_conflict_component_ids.length === 0, text: config.spec_conflict_component_ids.length === 0 ? 'Sem conflito de especificação' : 'Há conflito de especificação registrado' },
  ]
  return (
    <ul className={styles.criteria}>
      {criteria.map((criterion) => (
        <li key={criterion.text} data-ok={criterion.ok}>
          <Icon name={criterion.ok ? 'check' : 'alert'} size={16} />
          <span>{criterion.text}</span>
        </li>
      ))}
    </ul>
  )
}

function CompatChecks({ config }: { config: BuildConfigOut }) {
  const notices = configNotices(config)
  return (
    <div className={styles.block}>
      <h4 className={styles.heading}>Verificações de compatibilidade</h4>
      <ul className={styles.checks}>
        {config.compatibility_checks.map((check) => (
          <li key={check.rule} className={styles.check}>
            <div className={styles.checkHead}>
              <span className={styles.checkRule}>{ruleLabel(check.rule)}</span>
              <StatusPill status={COMPAT_LABELS[check.status]} variant="short" />
            </div>
            <p className={styles.checkText}>{checkText(check.code, check.reason)}</p>
            <p className={`${styles.code} mono`}>
              {check.code}: {check.reason}
            </p>
          </li>
        ))}
      </ul>
      {notices.map((notice) => (
        <p key={notice} className={styles.checkText}>
          {notice}
        </p>
      ))}
      {config.cpu_support ? (
        <p className={styles.note}>
          Processador conferido em {formatDateBR(config.cpu_support.checked_at)} na{' '}
          <ExternalLink href={config.cpu_support.source_url}>{config.cpu_support.source === 'store' ? 'página da loja' : config.cpu_support.bios_unlisted ? 'página do fabricante da placa-mãe' : 'lista do fabricante da placa-mãe'}</ExternalLink>.
        </p>
      ) : null}
      {boxedCoolerName(config) !== null && config.cpu.included_cooler ? (
        <p className={styles.note}>
          O <ExternalLink href={config.cpu.included_cooler.source_url}>anúncio do processador</ExternalLink> diz que o cooler vem na caixa. A altura, de {config.cpu.included_cooler.height_mm} mm, é{' '}
          <ExternalLink href={config.cpu.included_cooler.height_source_url}>desta página</ExternalLink>.
        </p>
      ) : null}
      {config.compatibility_notes.length > 0 ? (
        <p className={styles.note}>Notas: {config.compatibility_notes.join('; ')}</p>
      ) : null}
    </div>
  )
}

function PsuBreakdown({ config, catalogById }: { config: BuildConfigOut; catalogById: Index }) {
  const assessment = config.psu_assessment
  const psuWatts = assessment.psu_watts
  const boxedCooler = boxedCoolerName(config)
  const percent = psuWatts && psuWatts > 0 ? Math.min(100, Math.round((assessment.required_watts / psuWatts) * 100)) : null
  return (
    <div className={styles.block}>
      <h4 className={styles.heading}>
        Fonte de alimentação <span className={`${styles.method} mono`}>{assessment.method}</span>
      </h4>
      <div>
        <StatusPill status={PSU_LABELS[assessment.adequacy]} />
      </div>
      <p className={styles.checkText}>{plainPsuReason(assessment)}</p>
      {percent !== null ? (
        <div className={styles.meter}>
          <div className={styles.meterTrack} role="img" aria-label={`A estimativa exigida corresponde a ${percent}% da potência nominal da fonte`}>
            <div className={styles.meterFill} style={{ width: `${percent}%` }} />
          </div>
          <p className={`${styles.meterText} num`}>
            {assessment.required_watts} W exigidos de {psuWatts} W nominais
          </p>
        </div>
      ) : null}
      <DefinitionList
        columns={3}
        items={[
          { term: 'Nominal da fonte', value: psuWatts !== null ? `${psuWatts} W` : 'Não informada' },
          { term: 'Exigido (required)', value: `${assessment.required_watts} W` },
          ...(assessment.gpu_recommended_psu_watts !== null ? [{ term: 'Mínimo da placa de vídeo', value: `${assessment.gpu_recommended_psu_watts} W` }] : []),
          { term: 'Valores publicados', value: `${assessment.published_watts} W` },
          { term: 'Allowances do modelo', value: `${assessment.allowance_watts} W` },
          { term: 'Subtotal', value: `${assessment.subtotal_watts} W` },
          { term: `Margem de ${assessment.safety_margin_percent}%`, value: `${assessment.safety_margin_watts} W` },
        ]}
      />
      <table className={styles.table}>
        <caption className="sr-only">Consumo considerado por componente</caption>
        <thead>
          <tr>
            <th scope="col">Componente</th>
            <th scope="col" className={styles.right}>
              Watts
            </th>
            <th scope="col">Origem do valor</th>
          </tr>
        </thead>
        <tbody>
          {assessment.estimates.map((estimate) => (
            <tr key={`${estimate.component_type}-${estimate.component_id}`}>
              <td>
                <span className={styles.estimateType}>{CATEGORY_LABELS[estimate.component_type]}</span>
                {estimate.component_type === 'cooler' && boxedCooler !== null ? `${boxedCooler}, da caixa do processador` : <ComponentName id={estimate.component_id} catalogById={catalogById} />}
              </td>
              <td className={`${styles.right} num`}>{estimate.watts}</td>
              <td>
                <Badge tone={estimate.basis === 'published' ? 'neutral' : 'info'}>{BASIS_LABELS[estimate.basis]}</Badge>
                <span className={`${styles.code} mono`}> {estimate.source}</span>
              </td>
            </tr>
          ))}
        </tbody>
      </table>
      {assessment.missing_component_ids.length > 0 ? (
        <div>
          <p className={styles.note}>Sem consumo publicado:</p>
          <ComponentNames ids={assessment.missing_component_ids} catalogById={catalogById} />
        </div>
      ) : null}
      <p className={styles.note}>
        Uma estimativa não é medição. <Link to="/como-funciona#fonte">Como o método funciona</Link>.
      </p>
      <p className={`${styles.code} mono`}>
        {assessment.code}: {assessment.reason}
      </p>
    </div>
  )
}

function DataAlerts({ config, catalogById }: { config: BuildConfigOut; catalogById: Index }) {
  const groups = [
    { title: 'Sem preço na moeda', ids: config.missing_price_component_ids },
    { title: 'Preço desatualizado', ids: config.stale_price_component_ids },
    { title: 'Preço com aviso para conferir na loja', ids: config.aging_price_component_ids },
    { title: 'Oferta indisponível', ids: config.unavailable_component_ids },
    { title: 'Disponibilidade não informada', ids: config.availability_unknown_component_ids },
    { title: 'Preço apenas em outra moeda', ids: config.incomparable_price_component_ids },
    { title: 'Conflito de especificação', ids: config.spec_conflict_component_ids },
    { title: 'Sem consumo publicado', ids: config.power_missing_component_ids },
  ].filter((group) => group.ids.length > 0)
  if (groups.length === 0) return null
  return (
    <div className={styles.block}>
      <h4 className={styles.heading}>Alertas de dados</h4>
      {groups.map((group) => (
        <div key={group.title}>
          <p className={styles.alertTitle}>{group.title}</p>
          <ComponentNames ids={group.ids} catalogById={catalogById} />
        </div>
      ))}
    </div>
  )
}

/** Onde comprar: ofertas do catálogo por peça, com a saída para a loja explícita. */
function ConfigOffers({ config, catalogById }: { config: BuildConfigOut; catalogById: Index }) {
  const entries = configComponentIds(config).flatMap((id) => {
    const component = catalogById.get(id)
    return component ? [component] : []
  })
  if (entries.length === 0) {
    return <p className={styles.note}>O catálogo não carregou; as ofertas ficam indisponíveis por enquanto.</p>
  }
  return (
    <div>
      <ul className={styles.offers}>
        {entries.map((component) => {
          if (config.owned_component_ids.includes(component.id)) {
            return (
              <li key={component.id} className={styles.offer}>
                <div className={styles.offerInfo}>
                  <span className={styles.estimateType}>{CATEGORY_LABELS[component.component_type]}</span>
                  <span className={styles.offerName}>{component.short_name}</span>
                  <span className={styles.note}>Você já tem</span>
                </div>
              </li>
            )
          }
          // A oferta em destaque é a que o backend escolheu (`price_*`), a mesma que o motor soma.
          const price = componentPrice(component)
          const selectedOffer = component.prices.find((offer) => offer.id === component.price_id)
          const query = searchQuery(component)
          return (
            <li key={component.id} className={styles.offer}>
              <div className={styles.offerInfo}>
                <span className={styles.estimateType}>{CATEGORY_LABELS[component.component_type]}</span>
                <span className={styles.offerName}>{component.short_name}</span>
                {price ? (
                  <span className={`${styles.note} num`}>
                    {formatMoney(price.cents, price.currency)}
                    {price.pixCents !== null ? ` · ${pixText(price.pixCents, price.currency)}` : ''}
                    {component.import_tax_cents !== null ? ` · ${importText(component.import_tax_cents, price.currency)}` : ''}
                    {price.store ? ` · ${price.store}` : ''} · {provenanceInline(component.price_origin, price.observedIso)}
                  </span>
                ) : (
                  <span className={styles.note}>Sem preço registrado.</span>
                )}
              </div>
              {query
                ? searchStores().map((store) => (
                    <ExternalLink key={store.name} href={store.href(query)} sponsored aria-label={`Procurar na ${store.name}: ${component.short_name}`}>
                      {store.name}
                    </ExternalLink>
                  ))
                : null}
              {selectedOffer?.url ? (
                <ExternalLink href={offerHref(selectedOffer.id)} sponsored aria-label={`Ver na loja ${price?.store ?? selectedOffer.store}: ${component.short_name}`}>
                  Ver na loja
                </ExternalLink>
              ) : null}
            </li>
          )
        })}
      </ul>
      <p className={styles.note}>
        Ao abrir a loja você sai do Montaê. O preço pode ter mudado desde a observação e está sujeito à disponibilidade de estoque. {AFFILIATE_DISCLOSURE}
      </p>
    </div>
  )
}

export function ConfigWhy({ config, catalogById }: { config: BuildConfigOut; catalogById: Index }) {
  return (
    <div className={styles.why}>
      <div className={styles.block}>
        <h4 className={styles.heading}>Critérios</h4>
        <CriteriaList config={config} />
      </div>
      <CompatChecks config={config} />
      <PsuBreakdown config={config} catalogById={catalogById} />
      <DataAlerts config={config} catalogById={catalogById} />
      <Disclosure summary="Onde comprar">
        <ConfigOffers config={config} catalogById={catalogById} />
      </Disclosure>
      <Disclosure summary="Identificador técnico">
        <p className={`${styles.code} mono`}>{config.id}</p>
      </Disclosure>
    </div>
  )
}
