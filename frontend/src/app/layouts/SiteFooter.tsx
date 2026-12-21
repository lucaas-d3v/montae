import { useEffect, useState } from 'react'
import { Link } from 'react-router-dom'
import { getHealth } from '../../api/endpoints'
import { AFFILIATE_DISCLOSURE } from '../../features/catalog/affiliate'
import styles from './SiteFooter.module.css'

type EngineState = 'checking' | 'online' | 'offline'

function EngineStatus() {
  const [state, setState] = useState<EngineState>('checking')
  useEffect(() => {
    const controller = new AbortController()
    getHealth(controller.signal)
      .then((health) => setState(health.status === 'ok' ? 'online' : 'offline'))
      .catch(() => {
        if (!controller.signal.aborted) setState('offline')
      })
    return () => controller.abort()
  }, [])
  const text = state === 'checking' ? 'verificando' : state === 'online' ? 'respondendo' : 'sem resposta'
  return (
    <p className={styles.engine} data-state={state}>
      <span className={styles.dot} aria-hidden="true" /> Motor de recomendação: {text}
    </p>
  )
}

export function SiteFooter() {
  return (
    <footer className={styles.footer}>
      <div className={`container ${styles.inner}`}>
        <div className={styles.about}>
          <p className={styles.name}>Montaê</p>
          <p>Planejamento e montagem de PCs para o mercado brasileiro. Não vendemos peças, não temos estoque e não processamos pagamentos: a compra acontece na loja.</p>
          <p>Preços são registros do catálogo com data de observação, não cotações em tempo real.</p>
          <p>{AFFILIATE_DISCLOSURE}</p>
        </div>
        <nav aria-label="Rodapé" className={styles.links}>
          <Link to="/montar/orcamento">Montar por orçamento</Link>
          <Link to="/montar/pecas">Montar por peças</Link>
          <Link to="/catalogo">Catálogo</Link>
          <Link to="/como-funciona">Como funciona</Link>
          {/* Páginas estáticas geradas no build, fora do React Router. */}
          <a href="/pc-ate-4000-reais">PC até R$ 4.000</a>
          <a href="/pc-ate-5000-reais">PC até R$ 5.000</a>
          <a href="/pc-com-xeon">PC com Xeon</a>
        </nav>
        <EngineStatus />
      </div>
    </footer>
  )
}
