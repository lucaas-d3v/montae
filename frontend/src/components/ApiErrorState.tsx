import type { ReactNode } from 'react'
import { describeFailure, type ApiFailure } from '../api/errors'
import { Button, ButtonLink } from './ui/Button'
import { Disclosure } from './ui/Disclosure'
import { EmptyState } from './ui/EmptyState'
import type { IconName } from './ui/Icon'

interface ApiErrorStateProps {
  failure: ApiFailure
  onRetry?: () => void
  /** Ações adicionais, depois da ação de recuperação. */
  extraActions?: ReactNode
}

function isOffline(): boolean {
  return typeof navigator !== 'undefined' && navigator.onLine === false
}

/** Estado de erro único: o que aconteceu, como continuar e, à parte, o diagnóstico técnico. */
export function ApiErrorState({ failure, onRetry, extraActions }: ApiErrorStateProps) {
  const description = describeFailure(failure)
  const offline = failure.kind === 'network' && isOffline()
  const title = offline ? 'Você está sem conexão' : description.title
  const text = offline ? 'Reconecte-se à internet e tente novamente.' : description.description
  const icon: IconName = failure.kind === 'http' && failure.errorCode === 'NO_CONFIG_MATCH' ? 'question' : 'alert'
  return (
    <div role="alert">
      <EmptyState
        icon={icon}
        tone="error"
        title={title}
        description={
          <>
            <p>{text}</p>
            {description.technical ? (
              <Disclosure summary="Detalhes técnicos">
                <p className="mono text-xs text-secondary">{description.technical}</p>
              </Disclosure>
            ) : null}
          </>
        }
        actions={
          <>
            {description.action === 'retry' && onRetry ? (
              <Button variant="primary" onClick={onRetry}>
                Tentar novamente
              </Button>
            ) : null}
            {description.action === 'catalog' ? <ButtonLink to="/catalogo">Ver o catálogo</ButtonLink> : null}
            {extraActions}
          </>
        }
      />
    </div>
  )
}
