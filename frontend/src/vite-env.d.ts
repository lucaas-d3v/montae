/// <reference types="vite/client" />

interface ImportMetaEnv {
  /** URL base da API. Vazia ou ausente: mesma origem, atendida pelo proxy do Vite em desenvolvimento. */
  readonly VITE_API_BASE?: string
  /** Endereço do script do Umami. Sem ele e sem o id, não há analytics. */
  readonly VITE_ANALYTICS_SRC?: string
  readonly VITE_ANALYTICS_WEBSITE_ID?: string
}

interface ImportMeta {
  readonly env: ImportMetaEnv
}
