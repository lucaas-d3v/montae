import { describe, expect, it } from 'vitest'
import validation from '../test/fixtures/error-validation.json'
import { ApiError, describeFailure, isApiError, parseValidationIssues, toApiFailure, type ApiFailure } from './errors'

function http(status: number, errorCode: string | null, message: string | null = null, details: string | null = null): ApiFailure {
  return { kind: 'http', status, errorCode, message, details, issues: null }
}

describe('parseValidationIssues', () => {
  it('lê o details real do backend', () => {
    const issues = parseValidationIssues(validation.details)
    expect(issues?.[0]).toMatchObject({ type: 'greater_than_equal', loc: ['body', 'budget_cents'] })
    expect(issues?.some((issue) => issue.type === 'extra_forbidden')).toBe(true)
  })

  it('é defensivo com texto que não é lista', () => {
    expect(parseValidationIssues(null)).toBeNull()
    expect(parseValidationIssues('não é json')).toBeNull()
    expect(parseValidationIssues('{"a":1}')).toBeNull()
    expect(parseValidationIssues('[1, {"msg": "x"}]')).toEqual([{ type: 'unknown', loc: [], msg: 'x' }])
  })
})

describe('describeFailure', () => {
  it('associa erro de validação ao campo de orçamento, em português', () => {
    const description = describeFailure({
      kind: 'http',
      status: 422,
      errorCode: 'VALIDATION_ERROR',
      message: validation.message,
      details: validation.details,
      issues: parseValidationIssues(validation.details),
    })
    expect(description.fieldErrors['budget']).toBe('Informe um valor maior ou igual a zero.')
    expect(description.description).toContain('Campo não aceito')
    expect(description.action).toBe('budget')
  })

  it('usa message e details do contrato, nunca detail/explanation', () => {
    const description = describeFailure(http(422, 'NO_CONFIG_MATCH', 'Não foi possível gerar nenhuma configuração com o catálogo atual.', 'catálogo=empty; componentes=0'))
    expect(description.description).toBe('Não foi possível gerar nenhuma configuração com o catálogo atual.')
    expect(description.technical).toBe('catálogo=empty; componentes=0')
    expect(description.action).toBe('catalog')
  })

  it('tem saída para cada código e status do contrato', () => {
    const cases: ApiFailure[] = [
      { kind: 'network' },
      { kind: 'timeout', timeoutMs: 20_000 },
      { kind: 'aborted' },
      { kind: 'invalid_response', status: 200, detail: 'x' },
      http(422, 'UNSUPPORTED_OPTION'),
      http(501, 'NOT_IMPLEMENTED'),
      http(404, 'NOT_FOUND'),
      http(405, 'METHOD_NOT_ALLOWED'),
      http(400, 'BAD_REQUEST'),
      http(413, 'PAYLOAD_TOO_LARGE'),
      http(408, 'HTTP_408'),
      http(500, null),
      http(503, null),
      http(418, 'HTTP_418'),
    ]
    for (const failure of cases) {
      const description = describeFailure(failure)
      expect(description.title.length).toBeGreaterThan(0)
      expect(description.description.length).toBeGreaterThan(0)
    }
  })

  it('explica motor ocupado e excesso de consultas, com nova tentativa', () => {
    const busy = describeFailure(http(503, 'SERVICE_BUSY', 'O motor está ocupado agora.'))
    expect(busy.title).toBe('O motor está ocupado agora')
    expect(busy.action).toBe('retry')
    expect(busy.technical).toBeNull()
    const limited = describeFailure(http(429, 'RATE_LIMITED', 'Muitas consultas seguidas.'))
    expect(limited.title).toBe('Muitas consultas seguidas')
    expect(limited.action).toBe('retry')
    expect(limited.technical).toBeNull()
  })

  it('oferece nova tentativa em falhas transitórias', () => {
    expect(describeFailure({ kind: 'network' }).action).toBe('retry')
    expect(describeFailure({ kind: 'timeout', timeoutMs: 1000 }).action).toBe('retry')
    expect(describeFailure(http(500, null)).action).toBe('retry')
    expect(describeFailure(http(422, 'UNSUPPORTED_OPTION')).action).toBe('budget')
  })

  it('não mostra diagnóstico técnico como descrição', () => {
    const description = describeFailure({ kind: 'invalid_response', status: 200, detail: 'recommend.configs: esperado array' })
    expect(description.description).not.toContain('recommend.configs')
    expect(description.technical).toContain('recommend.configs')
  })
})

describe('normalização', () => {
  it('toApiFailure', () => {
    const failure: ApiFailure = { kind: 'network' }
    expect(toApiFailure(new ApiError(failure))).toBe(failure)
    expect(toApiFailure(new DOMException('x', 'AbortError'))).toEqual({ kind: 'aborted' })
    expect(toApiFailure(new TypeError('x'))).toEqual({ kind: 'network' })
    expect(isApiError(new ApiError(failure))).toBe(true)
    expect(isApiError(new Error('x'))).toBe(false)
  })
})
