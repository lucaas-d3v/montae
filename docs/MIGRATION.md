# Migração Zig → Python

## Estado anterior (auditado antes da migração)

- Backend em Zig 0.17.0 com servidor HTTP próprio.
- `zig build test`: 14/14 testes passavam logicamente, mas 11 vazamentos de
  memória faziam o comando terminar com código 1.
- `test/integration_test.py`: 17/17 verificações HTTP passavam contra o binário.
- `GET /health` e `GET /api/v1/catalog/components` funcionavam; o catálogo era
  sempre vazio.
- `POST /api/v1/mount/recommend` e `POST /api/v1/mount/compare` retornavam
  `501 NOT_IMPLEMENTED`, apesar de existir um motor de geração não integrado.
- O motor tratava preço ausente como zero, desativava a checagem com orçamento
  zero, ignorava moedas diferentes como zero e inventava consumo de 200 W/350 W
  para a PSU.
- `must_use_existing` era aceito no contrato e ignorado na prática.
- Ausência de dados de compatibilidade era aceita sem distinção no resultado.

## Implementação Python

- Domínio, catálogo, compatibilidade, geração, ranking e API separados em
  `app/`.
- FastAPI + Pydantic v2 + Uvicorn.
- Dinheiro em centavos inteiros com moeda explícita (`Money`).
- `pytest` para testes unitários e `TestClient`/`httpx2` para HTTP.
- Nenhuma persistência, fila, cache ou integração externa.
- Catálogo JSON versionável em `data/catalog.json`, com carregamento estrito e
  caminho alternativo por `MONTADOR_CATALOG_PATH`.

## Arquivos Zig removidos

- `build.zig`
- `src/` (todos os módulos Zig e `src/tests.zig`)
- `test/integration_test.py` (substituído pelos testes em `tests/integration/`)
- `.zig-cache/` e `zig-out/` (artefatos de build)
- diretório vazio `build_tools/`

## Mudanças de comportamento conscientes

1. **Preço ausente**: o total fica `None`/`indeterminate`; não é mais zero.
2. **Orçamento zero**: passa a ser aplicado; antes desativava a checagem.
3. **Moedas diferentes**: geram custo indeterminado; não são somadas nem
   tratadas como zero.
4. **Consumo da PSU**: não há mais estimativa fixa inventada. A metodologia
   `psu-v1` usa valores publicados de CPU/GPU, allowances documentadas para o
   restante do sistema e margem de 30%; sem dados críticos, a PSU é `unknown`.
5. **Compatibilidade desconhecida**: não é mais aceita como confirmada. A
   configuração é emitida com `compatibility: "unknown"` e não é recomendada.
6. **Orçamento excedido**: a configuração tecnicamente válida é preservada no
   motor com `financial_status: "over_budget"`; não entra em `rejected` e não é
   recomendada.
7. **`must_use_existing`**: valores não vazios retornam
   `422 UNSUPPORTED_OPTION`, em vez de serem silenciosamente ignorados.
8. **`recommend`**: agora integrado ao motor. `compare` continua `501` porque
   não há armazenamento de configurações.
9. **RAM**: a contagem de slots considera apenas componentes RAM; lista sem RAM
   retorna `unknown`. Slots inválidos continuam sendo ignorados.
10. **Tipos inesperados** em verificações de compatibilidade retornam `unknown`,
    em vez de seguir adiante sem validação.
11. **Catálogo**: IDs de componentes duplicados são rejeitados na construção.
12. **Ranking**: ordem totalmente determinística; totais desconhecidos nunca
    são tratados como menores preços; moedas diferentes não são comparadas.
13. **Catálogo real**: o padrão deixa de ser vazio e passa a carregar
    `data/catalog.json`. Arquivo ausente inicia como `unavailable`; arquivo
    válido vazio inicia como `empty`; arquivo corrompido falha no startup.
14. **Freshness**: a idade do preço é medida contra o tempo atual, não contra o
    `updated_at` do arquivo. Preço vencido permanece visível em
    `review_candidates` como `stale_price`, mas não é recomendado.
15. **Recomendação vs revisão**: `recommend` retorna `200` com
    `review_candidates` quando gera configurações mas nenhuma é confirmada,
    atual e dentro do orçamento; `422 NO_CONFIG_MATCH` fica restrito a zero
    configurações geradas.
16. **ECC registrada**: suporte só é confirmado quando a motherboard documenta
    explicitamente; caso contrário, a verificação permanece `unknown`.

## Comportamentos preservados

- CPU, motherboard, RAM, storage e PSU obrigatórios.
- GPU, cooler e gabinete opcionais, sempre escolhendo o primeiro candidato.
- Produto cartesiano com poda por incompatibilidade.
- Limite de combinações (`max_combos`; `0` significa ilimitado).
- Socket exato para CPU × motherboard e fallback por plataforma.
- Comparação de tipo de RAM sem diferenciar maiúsculas/minúsculas.
- Primeiro registro de preço na moeda solicitada.
- Critério de ranking por preço e desempate por id.

## Limitações remanescentes

- Sem persistência, histórico ou integração com lojas; `configs` e
  `review_candidates` têm paginação independente.
- O catálogo real é um snapshot manual, não atualizado automaticamente. A
  revisão posterior ampliou o snapshot para 32 componentes e 32 preços, com
  recomendações confirmadas em R$ 2.000,00 e R$ 3.000,00; R$ 1.000,00 continua
  bloqueado pelo piso de preços verificados (ver `README.md`).
- Sem checagem de PCIe, dimensões físicas, socket de cooler, form factor,
  capacidade de RAM, canais ou interfaces de storage.
- `in_stock` não é usado na seleção de preço.
- `must_use_existing` não implementado.
- `compare` não implementado.
- `prefer_lower_price=false` mantém o mesmo desempate por preço do motor
  anterior, portanto não altera a ordem observável.
