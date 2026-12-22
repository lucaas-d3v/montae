/// <reference types="vite/client" />

interface ImportMetaEnv {
  /** URL base da API. Vazia ou ausente: mesma origem, atendida pelo proxy do Vite em desenvolvimento. */
  readonly VITE_API_BASE?: string
  /** Código do site no GoatCounter. Vazia ou ausente: nenhuma visita é contada. */
  readonly VITE_GOATCOUNTER?: string
}

interface ImportMeta {
  readonly env: ImportMetaEnv
}

/** Os guias publicados e as peças de cada um, de `guides/guides.json`. Servido por `guideLinksPlugin`. */
declare module 'virtual:montae-guias' {
  const guides: readonly { path: string; label: string; group: string; parts: readonly string[] }[]
  export default guides
}
