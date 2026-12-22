import { useEffect, useMemo, useState } from 'react'
import type { ComponentType, PartOption } from '../../api/dto'
import { postOptions } from '../../api/endpoints'

const DEBOUNCE_MS = 150

export type PartFits = ReadonlyMap<string, PartOption>

/**
 * O que o motor diz de cada peça de uma categoria com as da bancada. `null` enquanto não há resposta para a
 * bancada atual: a lista continua usável, só que sem marcação. Uma falha aqui não merece alarme, porque a
 * bancada confere tudo de novo quando a peça entra.
 */
export function usePartOptions(componentIds: readonly string[], type: ComponentType, enabled: boolean): PartFits | null {
  const key = enabled ? `${type}:${[...componentIds].sort().join('|')}` : ''
  const [result, setResult] = useState<{ key: string; options: PartOption[] } | null>(null)
  useEffect(() => {
    if (key === '') return
    const controller = new AbortController()
    const timer = setTimeout(() => {
      const ids = key.slice(key.indexOf(':') + 1).split('|')
      postOptions(ids, type, controller.signal)
        .then((options) => setResult({ key, options }))
        .catch(() => undefined)
    }, DEBOUNCE_MS)
    return () => {
      clearTimeout(timer)
      controller.abort()
    }
  }, [key, type])
  const options = result?.key === key ? result.options : null
  return useMemo(() => (options ? new Map(options.map((option) => [option.component_id, option])) : null), [options])
}
