import { useEffect, useState } from 'react'
import { Link } from 'react-router-dom'
import { getHealth } from '../../api/endpoints'
import styles from './SiteFooter.module.css'

type EngineState = 'checking' | 'online' | 'offline'

function EngineStatus() {
  const [state, setState] = useState<EngineState>('checking')
  useEffect(() => {
    const controller = new AbortController()
    getHealth(controller.signal)
      // `degraded` é preço vencido: o motor responde, e a própria tela explica o preço.
      .then((health) => setState(health.status === 'ok' || health.status === 'degraded' ? 'online' : 'offline'))
      .catch(() => {
        if (!controller.signal.aborted) setState('offline')
      })
    return () => controller.abort()
  }, [])
  const text = state === 'checking' ? 'verificando' : state === 'online' ? 'respondendo' : 'sem resposta'
  return (
    <p className={styles.engine} data-state={state}>
      <span className={styles.dot} aria-hidden="true" /> Servidor: {text}
    </p>
  )
}

export function SiteFooter() {
  return (
    <footer className={styles.footer}>
      <div className={`container ${styles.inner}`}>
        <div className={styles.about}>
          <p className={styles.name}>Montaê</p>
          <p>Montamos listas de PCs com preços de lojas brasileiras. Não vendemos peças: a compra acontece na loja.</p>
          <p>
            Alguns links para lojas podem render comissão ao Montaê, sem custo para você. <Link to="/afiliados">Saiba mais</Link>.
          </p>
        </div>
        <nav aria-label="Rodapé" className={styles.links}>
          <Link to="/montar/orcamento">Montar por orçamento</Link>
          <Link to="/montar/pecas">Montar por peças</Link>
          <Link to="/catalogo">Peças e preços</Link>
          <Link to="/como-funciona">Como funciona</Link>
          {/* Páginas estáticas geradas no build, fora do React Router. */}
          <a href="/guias">Todos os guias</a>
          <a href="/como-montar-pc">Como montar o PC</a>
          <a href="/pc-pronto-ou-montar">PC pronto ou montar</a>
          <a href="/acessorios-para-pc">O que falta além das peças</a>
          <a href="/fps-por-placa-de-video">FPS por placa de vídeo</a>
          <a href="/pc-ate-1000-reais">PC até R$ 1.000</a>
          <a href="/pc-ate-1500-reais">PC até R$ 1.500</a>
          <a href="/pc-ate-2000-reais">PC até R$ 2.000</a>
          <a href="/pc-ate-3000-reais">PC até R$ 3.000</a>
          <a href="/pc-ate-4000-reais">PC até R$ 4.000</a>
          <a href="/pc-ate-8000-reais">PC até R$ 8.000</a>
          <a href="/comparar-rtx-4060-e-rx-7600">RTX 4060 ou RX 7600</a>
          <a href="/pc-gamer-barato">PC gamer barato</a>
          <a href="/melhor-placa-de-video-custo-beneficio">Melhor placa de vídeo</a>
          <a href="/processador-com-video-integrado">Processador com vídeo integrado</a>
          <a href="/pc-para-trabalho-e-estudo">PC para trabalho e estudo</a>
          <a href="/placa-mae-para-ryzen-5-5500">Placa-mãe para Ryzen 5 5500</a>
          <Link to="/contato">Contato</Link>
          <Link to="/termos">Termos de uso</Link>
          <Link to="/privacidade">Privacidade</Link>
          <Link to="/afiliados">Aviso de afiliados</Link>
        </nav>
        {import.meta.env.SSR ? null : <EngineStatus />}
      </div>
    </footer>
  )
}
