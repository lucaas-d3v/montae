import { useCallback, useEffect, useState } from 'react'
import type { MountRecommendResponse } from '../../api/dto'
import { recommendKey, type RecommendParams } from '../../api/endpoints'
import { toApiFailure, type ApiFailure } from '../../api/errors'
import { pinKey } from '../build/buildReducer'
import { acquireRecommend, peekCached } from './recommendClient'

export type RecommendStatus = 'idle' | 'loading' | 'success' | 'error'

export interface RecommendResult {
  status: RecommendStatus
  /** Resposta atual ou, durante a troca de página do mesmo orçamento, a anterior. */
  data: MountRecommendResponse | null
  failure: ApiFailure | null
  /** Há uma consulta em andamento, ainda que dados anteriores estejam visíveis. */
  isFetching: boolean
  retry: () => void
}

interface Settled {
  key: string
  attempt: number
  scope: string
  data: MountRecommendResponse | null
  failure: ApiFailure | null
}

function scopeOf(params: RecommendParams): string {
  return `${params.budgetCents}|${pinKey(params.mustUseExisting)}|${pinKey(params.ownedComponentIds)}|${params.buying?.pix ? 'pix' : ''}|${params.buying?.safe ? 'seguro' : ''}|${params.buying?.work ? 'trabalho' : ''}`
}

/**
 * Consulta o motor. `params` precisa ser estável (memoizado): é a identidade da consulta.
 * Trocar de consulta cancela a anterior, e consultas idênticas compartilham a mesma requisição.
 */
export function useRecommend(params: RecommendParams | null): RecommendResult {
  const [settled, setSettled] = useState<Settled | null>(null)
  const [attempt, setAttempt] = useState(0)

  useEffect(() => {
    if (!params) return
    const request = acquireRecommend(params)
    const { key } = request
    const scope = scopeOf(params)
    let active = true
    request.promise
      .then((data) => {
        if (active) setSettled({ key, attempt, scope, data, failure: null })
      })
      .catch((error: unknown) => {
        if (!active) return
        const failure = toApiFailure(error)
        if (failure.kind !== 'aborted') setSettled({ key, attempt, scope, data: null, failure })
      })
    return () => {
      active = false
      request.release()
    }
  }, [params, attempt])

  const retry = useCallback(() => setAttempt((value) => value + 1), [])

  if (!params) return { status: 'idle', data: null, failure: null, isFetching: false, retry }

  const key = recommendKey(params)
  if (settled?.key === key && settled.attempt === attempt) {
    if (settled.failure) return { status: 'error', data: null, failure: settled.failure, isFetching: false, retry }
    return { status: 'success', data: settled.data, failure: null, isFetching: false, retry }
  }
  const cached = peekCached(key)
  if (cached) return { status: 'success', data: cached, failure: null, isFetching: false, retry }
  const previous = settled?.scope === scopeOf(params) ? settled.data : null
  return { status: 'loading', data: previous, failure: null, isFetching: true, retry }
}
