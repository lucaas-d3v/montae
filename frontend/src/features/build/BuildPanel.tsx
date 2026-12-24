import { useEffect, useId, useMemo, useRef, useState } from 'react'
import { Link, useLocation } from 'react-router-dom'
import type { ComponentOut, KitOut } from '../../api/dto'
import { Alert } from '../../components/ui/Alert'
import { Badge } from '../../components/ui/Badge'
import { Button, ButtonLink } from '../../components/ui/Button'
import { Icon, type IconName } from '../../components/ui/Icon'
import { Skeleton } from '../../components/ui/Skeleton'
import { formatDateBR } from '../../lib/dates'
import { CATEGORY_LABELS, inSentence } from '../../lib/labels'
import { formatBRL, formatSignedBRL } from '../../lib/money'
import { listPath, recommendPath } from '../../lib/url'
import { useCatalog } from '../catalog/catalogStore'
import { formatMoney, importText, pixText, priceNotice } from '../catalog/price'
import { BenchCheckResult } from './BenchCheckResult'
import { benchOwnedIds, benchToBuyIds } from './buildReducer'
import { benchVerdict } from './benchVerdict'
import { computeSubtotal, coveredByCpu, kitOffer, resolveSlots, type Covered, type ResolvedSlot } from './subtotal'
import { useBenchCheck } from './useBenchCheck'
import { useBuildAnnouncement, useBuildBudget, useBuildBuying, useBuildDispatch, useBuildOrigin, useBuildOwned, useBuildSlots, useCanUndo } from './useBuild'
import styles from './BuildPanel.module.css'

function kitStore(kit: KitOut): string {
  const store = kitOffer(kit)?.store
  return store ? ` · ${store}` : ''
}

const NO_KITS: readonly KitOut[] = []
const EMPTY_INDEX: ReadonlyMap<string, ComponentOut> = new Map()

function SlotRow({ entry, catalogLoading, covered }: { entry: ResolvedSlot; catalogLoading: boolean; covered: Covered | undefined }) {
  const dispatch = useBuildDispatch()
  const label = CATEGORY_LABELS[entry.slot]
  const { component } = entry
  return (
    <li className={styles.slot} data-state={entry.state}>
      <div className={styles.slotHead}>
        <Icon name={entry.slot as IconName} size={16} className={styles.slotIcon} />
        <span className={styles.slotLabel}>
          {label}
        </span>
        {entry.state === 'empty' ? (
          <>
            <span className={styles.slotEmptyTag}>{covered?.tag ?? 'Vazio'}</span>
            <Link className={styles.slotPick} to={`/montar/pecas?tipo=${entry.slot}`} aria-label={`Escolher ${inSentence(label)}`}>
              Escolher
            </Link>
          </>
        ) : null}
        {!entry.owned && entry.state === 'no_price' ? <Badge>Sem preço</Badge> : null}
        {!entry.owned && !entry.kit && entry.priceCents !== null && component?.price_in_stock === false ? <Badge tone="error">Indisponível</Badge> : null}
        {!entry.owned && !entry.kit && entry.priceCents !== null && component && component.price_in_stock === null ? <Badge tone="warning">Estoque não informado</Badge> : null}
        {entry.state === 'insufficient' && !catalogLoading ? <Badge tone="warning">Dados insuficientes</Badge> : null}
        {entry.state !== 'empty' ? (
          <span className={styles.slotActions}>
            <Link className={styles.slotPick} to={`/montar/pecas?tipo=${entry.slot}`} aria-label={`Trocar ${inSentence(label)}`}>
              Trocar
            </Link>
            <button
              type="button"
              className={styles.iconButton}
              aria-label={`Remover ${inSentence(label)} da bancada`}
              title={`Remover ${inSentence(label)}`}
              onClick={() => dispatch({ type: 'removeSlot', slot: entry.slot, name: component?.short_name ?? label })}
            >
              <Icon name="close" size={16} />
            </button>
          </span>
        ) : null}
      </div>
      {entry.state === 'empty' ? (
        covered ? (
          <div className={styles.slotBody}>
            <span className={styles.slotMeta}>{covered.text}</span>
          </div>
        ) : null
      ) : (
        <div className={styles.slotBody}>
          <div className={styles.slotInfo}>
            {component ? (
              <Link className={styles.slotName} to={`/catalogo/${encodeURIComponent(component.id)}`}>
                {component.short_name}
              </Link>
            ) : catalogLoading ? (
              <Skeleton width="80%" />
            ) : (
              <span className={`${styles.slotMissing} mono`}>{entry.componentId}</span>
            )}
            {entry.owned && component ? (
              <span className={`${styles.slotPrice} num`}>Você já tem</span>
            ) : entry.kit ? (
              <span className={`${styles.slotPrice} num`}>{entry.slot === 'cpu' ? `Kit: ${formatBRL(entry.priceCents ?? 0)}${kitStore(entry.kit)}` : 'Vem no kit'}</span>
            ) : component && component.price_cents !== null && component.price_currency ? (
              <span className={`${styles.slotPrice} num`}>
                {formatMoney(component.price_cents, component.price_currency)}
                {component.price_store ? ` · ${component.price_store}` : ''}
                {component.price_freshness === 'stale' ? ' · desatualizado' : ''}
              </span>
            ) : null}
            {!entry.owned && !entry.kit && component?.price_currency && component.pix_price_cents !== null ? (
              <span className={`${styles.slotMeta} num`}>{pixText(component.pix_price_cents, component.price_currency)}</span>
            ) : null}
            {!entry.owned && !entry.kit && component?.price_currency && component.import_tax_cents !== null ? (
              <span className={`${styles.slotMeta} num`}>{importText(component.import_tax_cents, component.price_currency)}</span>
            ) : null}
            {!entry.owned && !entry.kit && component && component.price_cents !== null && component.price_freshness === 'aging' ? (
              <span className={styles.slotMeta}>{priceNotice(component.price_updated_at)}</span>
            ) : null}
            <button
              type="button"
              className={styles.ownedToggle}
              data-owned={entry.owned}
              aria-label={`${entry.owned ? 'Já tenho' : 'Vou comprar'}: marcar ${inSentence(label)} como ${entry.owned ? 'vou comprar' : 'já tenho'}`}
              onClick={() => dispatch({ type: 'toggleOwned', slot: entry.slot, name: component?.short_name ?? label })}
            >
              {entry.owned ? 'Já tenho' : 'Vou comprar'}
            </button>
          </div>
        </div>
      )}
    </li>
  )
}

/**
 * A bancada: oito slots, soma dos preços registrados e a avaliação do motor para as peças escolhidas.
 * Painel lateral no desktop; barra fixa com expansão no celular (só o CSS muda, o DOM é o mesmo).
 */
export function BuildPanel() {
  const slots = useBuildSlots()
  const owned = useBuildOwned()
  const budget = useBuildBudget()
  const buying = useBuildBuying()
  const origin = useBuildOrigin()
  const canUndo = useCanUndo()
  const announcement = useBuildAnnouncement()
  const dispatch = useBuildDispatch()
  const catalog = useCatalog()
  const location = useLocation()
  const [open, setOpen] = useState(false)
  const toggleRef = useRef<HTMLButtonElement>(null)
  const bodyId = useId()

  const byId = catalog.status === 'ready' ? catalog.byId : EMPTY_INDEX
  const kits = catalog.status === 'ready' ? catalog.data.kits : NO_KITS
  const resolved = useMemo(() => resolveSlots(slots, byId, owned, kits), [slots, byId, owned, kits])
  const subtotal = useMemo(() => computeSubtotal(resolved), [resolved])
  const covered = useMemo(() => coveredByCpu(resolved), [resolved])
  // Só conta o que falta escolher: um PC com vídeo integrado e cooler da caixa fecha com seis peças.
  const needed = resolved.length - Object.keys(covered).length
  const catalogLoading = catalog.status === 'idle' || catalog.status === 'loading'
  const hasParts = subtotal.filledCount > 0
  // Uma configuração do motor sem alterações já foi avaliada. Peça que saiu do catálogo não pode ser verificada.
  const checkIds = useMemo(
    () => (origin.type === 'config' ? [] : resolved.flatMap((entry) => (entry.component ? [entry.component.id] : []))),
    [origin.type, resolved],
  )
  const check = useBenchCheck(checkIds)
  const verdict = check.status === 'ready' ? benchVerdict(check.data) : null

  // No celular a barra cobre o pé da tela. Vazia no resultado e na página da peça, ela só esconde os botões de compra.
  const idle = !hasParts && !open && !canUndo && (location.pathname === '/montar/orcamento' || location.pathname.startsWith('/catalogo/'))

  // Navegar fecha a bancada expandida: ajuste durante a renderização, sem efeito em cascata.
  const locationKey = `${location.pathname}${location.search}`
  const [openedAt, setOpenedAt] = useState(locationKey)
  if (openedAt !== locationKey) {
    setOpenedAt(locationKey)
    setOpen(false)
  }

  useEffect(() => {
    if (!open) return
    const onKey = (event: KeyboardEvent) => {
      if (event.key === 'Escape') {
        setOpen(false)
        toggleRef.current?.focus()
      }
    }
    document.addEventListener('keydown', onKey)
    return () => document.removeEventListener('keydown', onKey)
  }, [open])

  const seenDates = resolved.flatMap((entry) => (!entry.owned && entry.component?.price_updated_at ? [entry.component.price_updated_at] : []))
  const oldestSeen = seenDates.length > 0 ? seenDates.reduce((a, b) => (a < b ? a : b)) : null
  const subtotalText = hasParts ? formatBRL(subtotal.knownCents) : '—'
  const difference = budget !== null && subtotal.complete ? budget - subtotal.knownCents : null

  return (
    <aside className={`${styles.panel} ${open ? styles.open : ''}`} aria-label="Bancada de montagem" data-idle={idle}>
      <div className="sr-only" role="status" aria-live="polite">
        {announcement}
      </div>

      <div className={styles.bar}>
        <button
          ref={toggleRef}
          type="button"
          className={styles.barToggle}
          aria-expanded={open}
          aria-controls={bodyId}
          onClick={() => setOpen((value) => !value)}
        >
          <Icon name="bench" size={20} className={styles.barIcon} />
          <span className={styles.barText}>
            <span className={styles.barTitle}>
              Bancada <span className="num">{subtotal.filledCount}/{needed}</span>
            </span>
            <span className={`${styles.barValue} num`}>
              {hasParts ? `${subtotalText}${subtotal.complete ? '' : ' (incompleto)'}` : 'Nenhuma peça'}
            </span>
            {verdict?.blocking ? (
              <span className={styles.barProblem}>
                <Icon name="alert" size={14} /> {verdict.title}
              </span>
            ) : null}
          </span>
          <Icon name="chevron-down" size={20} className={styles.barChevron} />
          <span className="sr-only">{open ? 'Fechar bancada' : 'Abrir bancada'}</span>
        </button>
      </div>

      <div id={bodyId} className={styles.body}>
        <header className={styles.header}>
          <h2 className={styles.title}>
            <Icon name="bench" size={18} className={styles.titleIcon} /> Bancada
          </h2>
          <span className={`${styles.counter} num`}>{subtotal.filledCount}/{needed} peças</span>
        </header>

        <dl className={styles.money}>
          <div className={styles.moneyRow}>
            <dt>Orçamento</dt>
            <dd className="num">{budget !== null ? formatBRL(budget) : <Link to="/montar/orcamento">Definir</Link>}</dd>
          </div>
          <div className={styles.moneyRow}>
            <dt>{subtotal.ownedCount > 0 ? 'Falta comprar' : 'Soma das peças'}</dt>
            <dd className={`num ${styles.subtotal}`}>{subtotalText}</dd>
          </div>
          {difference !== null ? (
            <div className={styles.moneyRow}>
              <dt>{difference >= 0 ? 'Sobra no orçamento' : 'Acima do orçamento'}</dt>
              <dd className="num">{formatSignedBRL(difference)}</dd>
            </div>
          ) : null}
        </dl>
        {hasParts && !subtotal.complete ? (
          <p className={styles.incomplete}>
            <Icon name="alert" size={14} /> Subtotal incompleto: {subtotal.missingCount} {subtotal.missingCount === 1 ? 'peça sem preço registrado' : 'peças sem preço registrado'}.
          </p>
        ) : null}
        {subtotal.unavailableCount > 0 ? (
          <p className={styles.incomplete}>
            <Icon name="alert" size={14} /> Inclui {subtotal.unavailableCount} {subtotal.unavailableCount === 1 ? 'peça indisponível' : 'peças indisponíveis'} na última verificação.
          </p>
        ) : null}
        {subtotal.unknownStockCount > 0 ? (
          <p className={styles.incomplete}>
            <Icon name="alert" size={14} /> Inclui {subtotal.unknownStockCount} {subtotal.unknownStockCount === 1 ? 'peça sem estoque informado' : 'peças sem estoque informado'}.
          </p>
        ) : null}
        <p className={styles.fineprint}>
          {oldestSeen ? `Preços vistos nas lojas desde ${formatDateBR(oldestSeen)}. Confira antes de comprar.` : 'Soma dos preços vistos nas lojas. Confira antes de comprar.'}
          {subtotal.ownedCount > 0 ? ' Peças marcadas como já tenho não entram na soma.' : null}
        </p>

        {catalog.status === 'error' ? (
          <Alert tone="error" live="none">
            Não foi possível carregar o catálogo; nomes e preços das peças ficam indisponíveis.
          </Alert>
        ) : null}

        <ol className={styles.slots}>
          {resolved.map((entry) => (
            <SlotRow key={entry.slot} entry={entry} catalogLoading={catalogLoading} covered={covered[entry.slot]} />
          ))}
        </ol>

        <div aria-live="polite">
          {hasParts ? (
            origin.type === 'config' ? (
              <Alert tone="info" live="none" title="Montagem do Montaê, sem alterações">
                <Link to={`${recommendPath(origin.budgetCents, [], benchOwnedIds(slots, owned), origin.buying)}&config=${encodeURIComponent(origin.configId)}`}>Ver a avaliação</Link>. Trocar uma peça desfaz esse vínculo.
              </Alert>
            ) : (
              <BenchCheckResult check={check} byId={byId} parts={slots} owned={owned} />
            )
          ) : null}
        </div>

        <div className={styles.actions}>
          {hasParts && subtotal.filledCount === needed ? (
            <ButtonLink size="sm" to={listPath(benchToBuyIds(slots, owned), benchOwnedIds(slots, owned), budget, buying)} iconEnd="arrow-right">
              Ver a lista de compras
            </ButtonLink>
          ) : origin.type === 'manual' && hasParts ? (
            <ButtonLink size="sm" to={recommendPath(budget, benchToBuyIds(slots, owned), benchOwnedIds(slots, owned), buying)} iconEnd="arrow-right">
              Completar a montagem
            </ButtonLink>
          ) : (
            <ButtonLink size="sm" to={recommendPath(budget, [], [], buying)} iconEnd="arrow-right">
              Montar por orçamento
            </ButtonLink>
          )}
          {canUndo ? (
            <Button size="sm" variant="ghost" onClick={() => dispatch({ type: 'undo' })}>
              Desfazer
            </Button>
          ) : hasParts ? (
            <Button size="sm" variant="ghost" onClick={() => dispatch({ type: 'clear' })}>
              Limpar bancada
            </Button>
          ) : null}
        </div>
      </div>
    </aside>
  )
}
