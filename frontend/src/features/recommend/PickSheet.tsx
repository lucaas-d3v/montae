import { useId, useRef, useState } from 'react'
import { Link } from 'react-router-dom'
import type { BuildConfigOut, ComponentOut, PsuAdequacy, WithoutRiskOut } from '../../api/dto'
import { offerHref } from '../../api/client'
import { Disclosure } from '../../components/ui/Disclosure'
import { Icon } from '../../components/ui/Icon'
import { exitAttributes } from '../../lib/analytics'
import { CONTACT_EMAIL } from '../../lib/contact'
import { formatDateBR } from '../../lib/dates'
import { ACCESSORIES_PAGE, notIncluded } from '../../lib/extras'
import { FPS_PAGE, fpsFor, fpsText } from '../../lib/fps'
import { inSentence } from '../../lib/labels'
import { formatBRL } from '../../lib/money'
import { ACCESSORIES, buttonsNote, searchNote, searchQuery, searchStores } from '../../lib/storeSearch'
import { shopLinks } from '../../lib/shopLinks'
import { DEFAULT_BUYING, listPath, type Buying } from '../../lib/url'
import { beforePaying, errorReportHref, whatsappHref, windowsNote, workNote } from './sheetHelpers'
import { AFFILIATE_DISCLOSURE } from '../catalog/affiliate'
import { importText, priceNotice } from '../catalog/price'
import { StoreSearch } from '../catalog/StoreSearch'
import { psuText } from './psuReason'
import { configNotices, configSummary, kitCategories, kitQuery, listText, pixTotal, purchases, sellersText, sheetRows, storageGb, wholeReais, type SheetRow } from './pickSummary'
import { configComponentIds } from './configHelpers'
import { SwapOptions } from './SwapOptions'
import styles from './PickSheet.module.css'

const ENOUGH: readonly PsuAdequacy[] = ['adequate_by_model', 'confirmed']

interface PickSheetProps {
  title: string
  config: BuildConfigOut
  /** `null` na lista aberta sem um valor. */
  budgetCents: number | null
  catalogById: ReadonlyMap<string, ComponentOut>
  /** Nível do título conforme a página. */
  headingLevel?: 2 | 3
  /** Versão de amostra da home: sem links de loja nem ações. Risco e avisos continuam, sempre antes do total. */
  sample?: boolean
  /** Como a montagem foi somada; `catalogById` vem de `catalogFor` com o mesmo valor. */
  buying?: Buying
  /** O PC equivalente sem o risco do kit, quando o motor achou um. */
  withoutRisk?: WithoutRiskOut | null
  onEdit?: () => void
  /** Troca uma peça e mantém as outras: recebe as que vão comprar e as que a pessoa já tem. */
  onSwap?: (toBuy: string[], owned: string[]) => void
}

function article(category: string): string {
  return ['Processador', 'Armazenamento', 'Cooler', 'Gabinete'].includes(category) ? 'no' : 'na'
}

function PriceBar({ rows, totalCents }: { rows: readonly SheetRow[]; totalCents: number }) {
  const largest = rows.reduce<SheetRow | null>((best, row) => ((row.cents ?? 0) > (best?.cents ?? 0) ? row : best), null)
  if (!largest || largest.cents === null) return null
  return (
    <div>
      <div className={styles.bar} aria-hidden="true">
        {rows.map((row) => (
          <span key={row.id} style={{ flexGrow: row.cents ?? 0 }} data-largest={row === largest} />
        ))}
      </div>
      <p className={styles.barText}>
        De cada R$ 100, R$ {Math.round((largest.cents / totalCents) * 100)} vão {largest.kit ? `no kit de ${kitCategories(rows)}` : `${article(largest.category)} ${inSentence(largest.category)}`}.
      </p>
    </div>
  )
}

function rowNotes(entry: ComponentOut | null, owned = false): string[] {
  if (owned || !entry || entry.price_currency === null) return []
  return [
    importText(entry.import_tax_cents, entry.price_currency),
    entry.price_freshness === 'aging' ? priceNotice(entry.price_updated_at) : null,
    entry.price_in_stock === false ? 'Esgotado quando vimos' : null,
  ].filter((note): note is string => note !== null)
}

function oldestDate(rows: readonly SheetRow[]): string | null {
  const dates = rows.flatMap((row) => (!row.owned && row.entry?.price_updated_at ? [row.entry.price_updated_at] : []))
  return dates.length > 0 ? dates.reduce((a, b) => (a < b ? a : b)) : null
}

interface RowProps {
  row: SheetRow
  sample: boolean
  cpuOwned: boolean
  /** O que mais vem no kit, na linha que leva o preço dele. */
  kitNote: string | null
  /** A busca do kit inteiro, na mesma linha. */
  kitSearch: string | null
  componentIds: readonly string[]
  catalogById: ReadonlyMap<string, ComponentOut>
  onSwap: ((component: ComponentOut) => void) | undefined
  /** Lugar da linha na folha, de 1 em diante, para a medição de saída. */
  position: number
}

function Row({ row, sample, cpuOwned, kitNote, kitSearch, componentIds, catalogById, onSwap, position }: RowProps) {
  const [swapping, setSwapping] = useState(false)
  const swapButton = useRef<HTMLButtonElement>(null)
  const optionsId = useId()
  const canSwap = onSwap !== undefined && !sample && !row.boxed && !row.owned && (row.kit === null || row.swapCents !== null)
  const component = row.owned || row.boxed ? undefined : catalogById.get(row.id)
  // O resto do kit já vem na compra dele: um botão ali faria a pessoa pagar duas vezes.
  const query = kitSearch ?? (component && row.kit === null ? searchQuery(component) : null)
  return (
    <li className={styles.row} {...(sample ? {} : exitAttributes({ tela: 'folha', categoria: row.entry?.component_type ?? catalogById.get(row.id)?.component_type, posicao: position }))}>
      <span className={styles.category}>
        <span>{row.category}</span>
        {canSwap ? (
          <button ref={swapButton} type="button" className={styles.swapToggle} aria-expanded={swapping} aria-controls={optionsId} aria-label={`Trocar ${inSentence(row.category)}`} onClick={() => setSwapping(!swapping)}>
            Trocar
          </button>
        ) : null}
      </span>
      <span className={styles.name}>
        {sample || row.boxed ? row.name : <Link to={`/catalogo/${encodeURIComponent(row.id)}`}>{row.name}</Link>}
        {row.boxed && cpuOwned && !sample ? <span className={styles.rowNote}>Se o seu processador veio sem cooler, some um à parte</span> : null}
        {kitNote ? <span className={styles.rowNote}>{kitNote}</span> : null}
        {rowNotes(row.entry, row.owned).map((note) => (
          <span key={note} className={styles.rowNote}>
            {note}
          </span>
        ))}
      </span>
      <span className={`${styles.price} num`}>
        {row.boxed ? 'Vem na caixa' : row.kit === 'part' ? 'Vem no kit' : row.owned ? 'Você já tem' : row.cents !== null ? formatBRL(row.cents) : 'Sem preço'}
        {!sample && !row.owned && row.entry?.price_id && row.entry.price_url ? (
          <a className={styles.source} href={offerHref(row.entry.price_id)} target="_blank" rel="sponsored noopener" {...exitAttributes({ tela: 'folha', loja: row.entry.price_store ?? undefined })}>
            Preço visto na {row.entry.price_store}
            <span className="sr-only">
              : {row.name} (abre em nova aba)
            </span>
          </a>
        ) : null}
      </span>
      {sample ? null : (
        <span className={styles.store}>
          {query
            ? shopLinks(query, kitSearch ? [] : (component?.prices ?? []), row.cents, 'folha').map((shop) => (
                <a key={shop.store} href={shop.href} target="_blank" rel="sponsored noopener" {...exitAttributes({ tela: 'folha', loja: shop.store })}>
                  {shop.label}
                  <span className="sr-only">
                    : {kitSearch ?? row.name} (abre em nova aba)
                  </span>
                </a>
              ))
            : null}
        </span>
      )}
      {canSwap && swapping ? (
        <SwapOptions
          id={optionsId}
          row={row}
          componentIds={componentIds}
          catalogById={catalogById}
          onChoose={(component) => {
            setSwapping(false)
            // A opção clicada some; o foco volta para a linha que ela mudou.
            swapButton.current?.focus()
            onSwap(component)
          }}
        />
      ) : null}
    </li>
  )
}

/** A montagem como um orçamento de loja impresso em formulário contínuo. */
export function PickSheet({ title, config, budgetCents, catalogById, headingLevel = 2, sample = false, buying = DEFAULT_BUYING, withoutRisk = null, onEdit, onSwap }: PickSheetProps) {
  const [copied, setCopied] = useState<string | null>(null)
  const rows = sheetRows(config, catalogById, buying.pix)
  const total = config.total_price_cents
  const pix = pixTotal(rows)
  const sellers = sellersText(rows)
  // Em Estudo e trabalho a placa não conta.
  const fps = buying.work ? null : fpsFor(config.gpu?.id)
  const left = total !== null && budgetCents !== null ? budgetCents - total : null
  const seenAt = oldestDate(rows)
  const Heading = headingLevel === 2 ? 'h2' : 'h3'
  const Subheading = headingLevel === 2 ? 'h3' : 'h4'
  const power = config.psu_assessment
  const notices = configNotices(config, buying.work)
  const risks = config.kit?.risks ?? []

  const componentIds = configComponentIds(config)
  const swap = (row: SheetRow, component: ComponentOut) => {
    const toBuy = componentIds.filter((id) => !config.owned_component_ids.includes(id))
    onSwap?.(toBuy.map((id) => (id === row.id ? component.id : id)), config.owned_component_ids)
    setCopied(`${row.category}: ${row.name} trocado por ${component.short_name}.`)
  }

  const cpuOwned = config.owned_component_ids.includes(config.cpu.id)
  const stores = searchStores()

  const copy = async (text: string, message: string) => {
    try {
      await navigator.clipboard.writeText(text)
      setCopied(message)
    } catch {
      setCopied('Não deu para copiar neste navegador.')
    }
  }
  const toBuy = componentIds.filter((id) => !config.owned_component_ids.includes(id))
  // O link que vai para outra pessoa é o da lista fixa: o da página de orçamento recalcula e pode mostrar outro PC.
  const stableUrl = `${window.location.origin}${listPath(toBuy, config.owned_component_ids, budgetCents, buying)}`
  const extras = notIncluded({ storageGb: storageGb(config), boardOwned: config.owned_component_ids.includes(config.motherboard.id), purchases: purchases(rows) })
  const listNotices = [...risks.map((risk) => `Risco: ${risk}`), ...notices]
  const fullList = () => listText(title, rows, total, stableUrl, listNotices, buying.pix, extras.map((extra) => `${extra.label}: ${extra.text}`), seenAt ? formatDateBR(seenAt) : null)
  const checklist = beforePaying(rows, risks.length > 0)
  const windows = windowsNote(config)
  // O resumo é o título da caixa: a pessoa lê o risco antes de qualquer preço ou botão, e uma vez só.
  const riskSummary = config.kit?.risk_summary ?? null

  const share = async () => {
    if (typeof navigator.share !== 'function') return copy(stableUrl, 'Link copiado.')
    try {
      await navigator.share({ title: `${title} no Montaê`, url: stableUrl })
    } catch {
      // Fechar a janela de compartilhamento não é erro.
    }
  }

  return (
    <article className={styles.sheet} aria-label={title} data-sample={sample} data-print-root={sample ? undefined : ''}>
      <header className={styles.head}>
        <Heading className={styles.title}>{title}</Heading>
        <p className={styles.summary}>{configSummary(config)}</p>
      </header>

      {risks.length > 0 ? (
        <section className={`${styles.notice} ${styles.risks}`}>
          <Icon name="alert" size={18} />
          <div>
            <Subheading>{riskSummary ? `Tem risco: ${riskSummary}` : 'Tem risco'}</Subheading>
            <ul>
              {risks.map((risk) => (
                <li key={risk}>{risk}</li>
              ))}
            </ul>
            {withoutRisk && total !== null ? (
              <p>
                Sem esse risco, um PC igual ou melhor sai por <span className="num">{formatBRL(withoutRisk.total_price_cents)}</span>, <span className="num">{formatBRL(withoutRisk.total_price_cents - total)}</span> a mais.{' '}
                <Link to={listPath(withoutRisk.component_ids.filter((id) => !config.owned_component_ids.includes(id)), config.owned_component_ids, budgetCents, buying)}>Ver esse PC</Link>
              </p>
            ) : (
              <p>Se não quiser esse risco, monte no modo Seguro.</p>
            )}
          </div>
        </section>
      ) : null}

      {notices.length > 0 ? (
        <section className={`${styles.notice} ${styles.risks}`}>
          <Icon name="alert" size={18} />
          <div>
            <Subheading>O que conferir</Subheading>
            <ul>
              {notices.map((notice) => (
                <li key={notice}>{notice}</li>
              ))}
            </ul>
          </div>
        </section>
      ) : null}

      {total !== null ? <PriceBar rows={rows} totalCents={total} /> : null}

      {!sample && stores.length > 0 ? <p className={styles.buttonsNote}>{buttonsNote(stores)}</p> : null}

      <ul className={styles.rows}>
        {rows.map((row, index) => (
          <Row key={row.category} position={index + 1} row={row} sample={sample} cpuOwned={cpuOwned} kitNote={row.kit === 'lead' ? `Kit num anúncio só: ${kitCategories(rows)}` : null} kitSearch={row.kit === 'lead' ? kitQuery(rows) : null} componentIds={componentIds} catalogById={catalogById} onSwap={onSwap ? (component) => swap(row, component) : undefined} />
        ))}
      </ul>

      <div className={styles.totals}>
        <p className={styles.total}>
          <span>{config.owned_component_ids.length > 0 ? 'Falta comprar' : 'Total'}{buying.pix ? ' no PIX' : ''}</span>
          <strong className="num">{total !== null ? formatBRL(total) : 'Sem preço completo'}</strong>
        </p>
        {pix ? (
          <p className={styles.pix}>
            <span>{buying.pix ? 'No cartão' : 'Pagando no PIX'}</span>
            <span className="num">{formatBRL(buying.pix ? pix.cardCents : pix.cents)}</span>
          </p>
        ) : null}
        {left !== null && budgetCents !== null && !sample ? <p className={`${styles.left} num`}>{left >= 0 ? `Sobram ${formatBRL(left)} dos seus ${wholeReais(budgetCents)}.` : `São ${formatBRL(-left)} a mais do que os seus ${wholeReais(budgetCents)}.`}</p> : null}
      </div>

      {sample ? null : (
        <>
          <div className={styles.actions}>
            <a className={styles.primary} href={whatsappHref(title, total, stableUrl)} target="_blank" rel="noopener">
              <Icon name="share" size={16} /> Mandar no WhatsApp
            </a>
            <button type="button" className={styles.secondary} onClick={() => void copy(fullList(), 'Lista copiada, com o que fica fora da conta.')}>
              <Icon name="clipboard" size={16} /> Copiar lista
            </button>
            {onEdit ? (
              <button type="button" className={styles.secondary} onClick={onEdit}>
                Editar na bancada
              </button>
            ) : null}
            <button type="button" className={styles.secondary} onClick={() => void share()}>
              Compartilhar
            </button>
            <button type="button" className={styles.secondary} onClick={() => window.print()}>
              <Icon name="printer" size={16} /> Imprimir ou PDF
            </button>
            <span role="status" className={styles.feedback}>
              {copied}
            </span>
          </div>

          {/* Curtas e de confiança: quem vende e o que as fichas confirmam ficam à vista. */}
          <p className={styles.checks}>
            {config.compatibility === 'confirmed' ? 'As fichas das peças confirmam que elas funcionam juntas. ' : null}
            {config.compatibility === 'unknown' && risks.length > 0 && config.recommendation_status === 'recommended' ? 'As fichas confirmam o resto, mas não o que está no aviso de risco. ' : null}
            {power.psu_watts !== null && power.required_watts > 0 && ENOUGH.includes(power.adequacy) ? psuText(power) : null}
          </p>
          {sellers ? <p className={`${styles.checks} ${styles.sellers}`}>{sellers}</p> : null}

          <Disclosure summary="Antes de pagar: o que conferir e o que fica fora da conta" className={styles.before}>
            <div className={styles.beforeBody}>
              {checklist.length > 0 ? (
                <section className={styles.extras}>
                  <Subheading>Na hora de comprar</Subheading>
                  <ul className={styles.checklist}>
                    {checklist.map((item) => (
                      <li key={item}>{item}</li>
                    ))}
                  </ul>
                </section>
              ) : null}
              {buying.work ? (
                <section className={styles.extras}>
                  <Subheading>Para estudo e trabalho</Subheading>
                  <p>{workNote(config)}</p>
                </section>
              ) : null}
              {windows ? (
                <section className={styles.extras}>
                  <Subheading>Sobre o Windows 11</Subheading>
                  <p>{windows}</p>
                </section>
              ) : null}
              <section className={styles.extras}>
                <Subheading>O que não entra nesta conta</Subheading>
                <ul>
                  {extras.map((extra) => (
                    <li key={extra.label}>
                      <strong>{extra.label}:</strong> {extra.text}
                    </li>
                  ))}
                </ul>
              </section>
              {stores.length > 0 ? (
                <section className={`${styles.extras} ${styles.search}`} {...exitAttributes({ tela: 'acessorios' })}>
                  <Subheading>Falta para usar o PC</Subheading>
                  <StoreSearch items={ACCESSORIES} stores={stores} />
                  <p>
                    <a href={ACCESSORIES_PAGE}>O que olhar em cada um, e o que pode esperar</a>
                  </p>
                  <p className={styles.fine}>{searchNote(stores)}</p>
                </section>
              ) : null}
              {fps ? (
                <p className={`${styles.checks} ${styles.fps}`}>
                  {fpsText(fps, config.gpu?.id)} <a href={FPS_PAGE}>Ver os testes e o que muda no seu PC</a>
                </p>
              ) : null}
            </div>
          </Disclosure>

          <p className={styles.next}>
            {/* Páginas estáticas, fora do React Router. */}
            Em dúvida? <a href="/pc-pronto-ou-montar">Compare com PC pronto</a>. As peças chegaram? <a href="/como-montar-pc">Veja como montar o PC</a>. Achou um erro neste PC? <a href={errorReportHref(CONTACT_EMAIL, title, stableUrl)}>Avise a gente</a>.
          </p>
          <p className={styles.fine}>
            {seenAt ? `Preços vistos nas lojas em ${formatDateBR(seenAt)}. Podem ter mudado, sujeitos à disponibilidade de estoque. ` : ''}
            {pix && pix.withoutPix.length > 0 ? `No PIX, entram pelo preço normal, porque a loja não informa outro: ${pix.withoutPix.join(', ')}. ` : ''}
            {AFFILIATE_DISCLOSURE}
          </p>
          <p className={styles.printed}>Lista do Montaê. Preços e links atualizados: {stableUrl}</p>
        </>
      )}
    </article>
  )
}
