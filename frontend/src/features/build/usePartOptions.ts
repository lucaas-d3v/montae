import { useEffect, useMemo, useState } from 'react'
import type { ComponentType, PartOption } from '../../api/dto'
import { postOptions } from '../../api/endpoints'
import { toApiFailure } from '../../api/errors'

const DEBOUNCE_MS = 150

export type PartFits = ReadonlyMap<string, PartOption>

/** O que o motor diz de cada peça de uma categoria com as outras escolhidas. */
export function usePartOptionsState(componentIds: readonly string[], type: ComponentType, enabled: boolean): { fits: PartFits | null; failed: boolean } {
  const key = enabled ? `${type}:${[...componentIds].sort().join('|')}` : ''
  const [result, setResult] = useState<{ key: string; options: PartOption[] | null } | null>(null)
  useEffect(() => {
    if (key === '') return
    const controller = new AbortController()
    const timer = setTimeout(() => {
      const ids = key.slice(key.indexOf(':') + 1).split('|')
      postOptions(ids, type, controller.signal)
        .then((options) => setResult({ key, options }))
        .catch((error: unknown) => {
          if (toApiFailure(error).kind !== 'aborted') setResult({ key, options: null })
        })
    }, DEBOUNCE_MS)
    return () => {
      clearTimeout(timer)
      controller.abort()
    }
  }, [key, type])
  const options = result?.key === key ? result.options : null
  const fits = useMemo(() => (options ? new Map(options.map((option) => [option.component_id, option])) : null), [options])
  return { fits, failed: key !== '' && result?.key === key && result.options === null }
}

/**
 * Só as respostas, `null` enquanto não há uma para a bancada atual: a lista continua usável, só que sem
 * marcação. Uma falha aqui não merece alarme, porque a bancada confere tudo de novo quando a peça entra.
 */
export function usePartOptions(componentIds: readonly string[], type: ComponentType, enabled: boolean): PartFits | null {
  return usePartOptionsState(componentIds, type, enabled).fits
}
