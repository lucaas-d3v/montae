import { useCallback, useEffect, useState } from 'react'
import type { MountCheckResponse } from '../../api/dto'
import { postCheck } from '../../api/endpoints'
import { toApiFailure } from '../../api/errors'
import { DEFAULT_BUYING, type Buying } from '../../lib/url'

/** Espera curta para que trocas em sequência virem uma consulta só. */
const DEBOUNCE_MS = 150

const NONE: readonly string[] = []

export type BenchCheck = { status: 'idle' } | { status: 'loading' } | { status: 'error'; retry: () => void } | { status: 'ready'; data: MountCheckResponse }

type Result = { key: string; data: MountCheckResponse } | { key: string; data: null }

/**
 * Avaliação do motor para as peças da bancada. O resultado só vale para as peças que o geraram: ao trocar
 * uma delas, volta a `loading` na mesma renderização, sem mostrar o veredito antigo.
 */
export function useBenchCheck(componentIds: readonly string[], ownedIds: readonly string[] = NONE, buying: Buying = DEFAULT_BUYING): BenchCheck {
  const key = componentIds.length === 0 ? '' : [componentIds, ownedIds, [...(buying.pix ? ['pix'] : []), ...(buying.safe ? ['seguro'] : [])]].map((ids) => [...ids].sort().join('|')).join('#')
  const [result, setResult] = useState<Result | null>(null)
  const [attempt, setAttempt] = useState(0)
  useEffect(() => {
    if (key === '') return
    const controller = new AbortController()
    const timer = setTimeout(() => {
      const [ids = [], owned = [], how = []] = key.split('#').map((list) => list.split('|').filter(Boolean))
      postCheck(ids, owned, { pix: how.includes('pix'), safe: how.includes('seguro'), work: false }, controller.signal)
        .then((data) => setResult({ key, data }))
        .catch((error: unknown) => {
          if (toApiFailure(error).kind !== 'aborted') setResult({ key, data: null })
        })
    }, DEBOUNCE_MS)
    return () => {
      clearTimeout(timer)
      controller.abort()
    }
  }, [key, attempt])
  const retry = useCallback(() => {
    setResult(null)
    setAttempt((value) => value + 1)
  }, [])
  if (key === '') return { status: 'idle' }
  if (result?.key !== key) return { status: 'loading' }
  return result.data ? { status: 'ready', data: result.data } : { status: 'error', retry }
}
