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
4. **Consumo da PSU**: não há mais estimativa fixa inventada. A estimativa usa
   somente specs explícitas; sem dados completos, a PSU é `unknown`.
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

- Sem persistência, histórico, paginação ou integração com lojas.
- Sem cadastro real de catálogo; o catálogo padrão é vazio.
- Sem checagem de PCIe, dimensões físicas, socket de cooler, form factor,
  capacidade de RAM, canais ou interfaces de storage.
- `in_stock` não é usado na seleção de preço.
- `must_use_existing` não implementado.
- `compare` não implementado.
- `prefer_lower_price=false` mantém o mesmo desempate por preço do motor
  anterior, portanto não altera a ordem observável.
