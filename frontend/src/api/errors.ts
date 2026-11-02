/** Falhas normalizadas da comunicação com o backend e sua tradução para a interface. */

export interface ValidationIssue {
  type: string
  loc: Array<string | number>
  msg: string
}

export type ApiFailure =
  | { kind: 'network' }
  | { kind: 'timeout'; timeoutMs: number }
  | { kind: 'aborted' }
  | { kind: 'invalid_response'; status: number; detail: string }
  | {
      kind: 'http'
      status: number
      errorCode: string | null
      message: string | null
      details: string | null
      issues: ValidationIssue[] | null
    }

export class ApiError extends Error {
  readonly failure: ApiFailure

  constructor(failure: ApiFailure) {
    super(summarize(failure))
    this.name = 'ApiError'
    this.failure = failure
  }
}

export function isApiError(error: unknown): error is ApiError {
  return error instanceof ApiError
}

export function toApiFailure(error: unknown): ApiFailure {
  if (isApiError(error)) return error.failure
  if (error instanceof DOMException && error.name === 'AbortError') return { kind: 'aborted' }
  return { kind: 'network' }
}

function summarize(failure: ApiFailure): string {
  switch (failure.kind) {
    case 'network':
      return 'falha de rede'
    case 'timeout':
      return `tempo esgotado após ${failure.timeoutMs} ms`
    case 'aborted':
      return 'requisição cancelada'
    case 'invalid_response':
      return `resposta inválida (${failure.status}): ${failure.detail}`
    case 'http':
      return `HTTP ${failure.status} ${failure.errorCode ?? ''}`.trim()
  }
}

/** `details` de `VALIDATION_ERROR` é o JSON da lista de erros do Pydantic; parse defensivo. */
export function parseValidationIssues(details: string | null): ValidationIssue[] | null {
  if (!details) return null
  try {
    const parsed: unknown = JSON.parse(details)
    if (!Array.isArray(parsed)) return null
    const issues: ValidationIssue[] = []
    for (const entry of parsed) {
      if (typeof entry !== 'object' || entry === null) continue
      const record = entry as Record<string, unknown>
      const loc = Array.isArray(record['loc'])
        ? record['loc'].filter((part): part is string | number => typeof part === 'string' || typeof part === 'number')
        : []
      issues.push({
        type: typeof record['type'] === 'string' ? record['type'] : 'unknown',
        loc,
        msg: typeof record['msg'] === 'string' ? record['msg'] : '',
      })
    }
    return issues
  } catch {
    return null
  }
}

export type RecoveryAction = 'retry' | 'catalog' | 'budget' | 'none'

export interface FailureDescription {
  title: string
  description: string
  action: RecoveryAction
  /** Erros associáveis a campos do formulário (`budget` é o campo de orçamento). */
  fieldErrors: Record<string, string>
  /** Texto diagnóstico do backend, para quem quiser detalhes; nunca substitui a descrição. */
  technical: string | null
}

const ISSUE_MESSAGES: Record<string, string> = {
  greater_than_equal: 'Informe um valor maior ou igual a zero.',
  less_than_equal: 'Valor acima do limite aceito.',
  int_type: 'Informe um número inteiro.',
  int_parsing: 'Informe um número inteiro.',
  int_parsing_size: 'Número grande demais.',
  missing: 'Campo obrigatório.',
  extra_forbidden: 'Campo não aceito pela API.',
  enum: 'Valor não aceito.',
  bool_type: 'Valor deve ser verdadeiro ou falso.',
  list_type: 'Valor deve ser uma lista.',
  string_type: 'Valor deve ser um texto.',
  json_invalid: 'O corpo enviado não é um JSON válido.',
}

function fieldFor(issue: ValidationIssue): string | null {
  const [section, name] = issue.loc
  if (section === 'body' && name === 'budget_cents') return 'budget'
  if (section === 'query' && typeof name === 'string') return name
  return null
}

export function describeFailure(failure: ApiFailure): FailureDescription {
  switch (failure.kind) {
    case 'network':
      return {
        title: 'Não conseguimos falar com o motor do Montaê',
        description: 'Verifique sua conexão ou se o backend está em execução e tente novamente.',
        action: 'retry',
        fieldErrors: {},
        technical: null,
      }
    case 'timeout':
      return {
        title: 'O motor demorou demais para responder',
        description: `A requisição foi cancelada após ${Math.round(failure.timeoutMs / 1000)} segundos. Tente novamente.`,
        action: 'retry',
        fieldErrors: {},
        technical: null,
      }
    case 'aborted':
      return {
        title: 'Requisição cancelada',
        description: 'Uma nova consulta substituiu a anterior.',
        action: 'none',
        fieldErrors: {},
        technical: null,
      }
    case 'invalid_response':
      return {
        title: 'O motor respondeu de forma inesperada',
        description: 'A resposta não corresponde ao contrato da API. Tente novamente; se persistir, o backend pode estar em outra versão.',
        action: 'retry',
        fieldErrors: {},
        technical: failure.detail,
      }
    case 'http':
      return describeHttp(failure)
  }
}

function describeHttp(failure: Extract<ApiFailure, { kind: 'http' }>): FailureDescription {
  const technical = failure.details
  switch (failure.errorCode) {
    case 'VALIDATION_ERROR': {
      const fieldErrors: Record<string, string> = {}
      const loose: string[] = []
      for (const issue of failure.issues ?? []) {
        const message = ISSUE_MESSAGES[issue.type] ?? issue.msg
        const field = fieldFor(issue)
        if (field) fieldErrors[field] = message
        else loose.push(message)
      }
      return {
        title: 'O pedido não foi aceito pelo motor',
        description:
          loose.length > 0 ? loose.join(' ') : Object.keys(fieldErrors).length > 0 ? 'Corrija o campo indicado e tente de novo.' : (failure.message ?? 'Requisição inválida.'),
        action: 'budget',
        fieldErrors,
        technical,
      }
    }
    case 'NO_CONFIG_MATCH':
      return {
        title: 'Nenhuma configuração pôde ser gerada',
        description:
          failure.message ?? 'O catálogo atual não permite gerar nenhuma configuração completa.',
        action: 'catalog',
        fieldErrors: {},
        technical,
      }
    case 'UNSUPPORTED_OPTION':
      return {
        title: 'Ainda não é possível montar a partir de peças escolhidas',
        description: 'O motor não aceita peças obrigatórias nesta versão. Use a montagem por orçamento.',
        action: 'budget',
        fieldErrors: {},
        technical,
      }
    case 'NOT_IMPLEMENTED':
      return {
        title: 'Recurso ainda não disponível',
        description: failure.message ?? 'Este recurso não existe nesta versão do backend.',
        action: 'none',
        fieldErrors: {},
        technical,
      }
    case 'NOT_FOUND':
      return {
        title: 'Rota não encontrada no backend',
        description: 'O frontend chamou um endereço que o backend não conhece. Pode haver diferença de versão.',
        action: 'retry',
        fieldErrors: {},
        technical,
      }
    case 'METHOD_NOT_ALLOWED':
      return {
        title: 'Método não aceito pelo backend',
        description: 'Pode haver diferença de versão entre frontend e backend.',
        action: 'retry',
        fieldErrors: {},
        technical,
      }
    case 'SERVICE_BUSY':
      return {
        title: 'O motor está ocupado agora',
        description: 'Muitas consultas estão em andamento. Tente novamente em alguns segundos.',
        action: 'retry',
        fieldErrors: {},
        technical: null,
      }
    case 'RATE_LIMITED':
      return {
        title: 'Muitas consultas seguidas',
        description: 'Aguarde alguns segundos e tente novamente.',
        action: 'retry',
        fieldErrors: {},
        technical: null,
      }
    case 'PAYLOAD_TOO_LARGE':
      return {
        title: 'Pedido grande demais',
        description: 'O backend recusou o tamanho da requisição.',
        action: 'retry',
        fieldErrors: {},
        technical,
      }
    case 'BAD_REQUEST':
      return {
        title: 'Pedido inválido',
        description: 'O backend não conseguiu interpretar a requisição.',
        action: 'retry',
        fieldErrors: {},
        technical,
      }
    default:
      if (failure.status === 408) {
        return {
          title: 'O backend encerrou a espera',
          description: 'O corpo do pedido não chegou a tempo. Tente novamente.',
          action: 'retry',
          fieldErrors: {},
          technical,
        }
      }
      if (failure.status >= 500) {
        return {
          title: 'O motor encontrou um erro interno',
          description: 'Tente novamente em instantes.',
          action: 'retry',
          fieldErrors: {},
          technical,
        }
      }
      return {
        title: `O pedido não pôde ser processado (código ${failure.status})`,
        description: failure.message ?? 'Tente novamente.',
        action: 'retry',
        fieldErrors: {},
        technical,
      }
  }
}
