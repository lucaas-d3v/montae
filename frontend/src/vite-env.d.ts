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
