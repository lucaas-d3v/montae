# Atualização de preços (coleta manual)

**Responsável: Lucas** (decidido na revisão da Fase Zero, 01/11/2026). O catálogo não se atualiza sozinho. Sem esta
rotina, o site para de recomendar.

**Exceção temporária (C-02, 02/11/2026).** A especificação só admite preços de API ou feed oficial (RF-32). Até a
primeira integração oficial (M8), o proprietário autorizou manter a coleta manual, desde que cada preço seja
identificado como manual e mostre a data da verificação. Dado vencido não entra em recomendação. A exceção não
autoriza manter a coleta manual por tempo indeterminado.

| Item | Situação em 02/11/2026 |
| --- | --- |
| Preços da KaBuM! (26) | Verificados em 01/11/2026; **vencem em 08/11/2026** |
| Preços da Amazon (11) | Verificados em 25/10/2026; **vencidos desde 01/11/2026**, fora das recomendações |
| Validade | **7 dias** desde a verificação; aviso a partir de 2 dias antes |
| Origem | Todos os registros com `"origin": "manual"` |

## Com que frequência

Pelo menos a cada 7 dias, idealmente quando `make check-prices` avisar (2 dias antes do vencimento). Em 7 dias, de
25/10 a 01/11/2026, 5 de 24 ofertas da KaBuM! esgotaram e 10 mudaram de preço, com variação de até 23%.

## Passo a passo

1. Rode `make check-prices`: ele lista o que venceu, o que vence em até 2 dias e o que está sem estoque.
2. Abra a URL de cada oferta e registre em `data/catalog.json`:
   - `price_cents`: o preço regular, em centavos inteiros;
   - `in_stock`: `true` ou `false`, conforme a página;
   - `observed_at`: o instante da verificação, com fuso (por exemplo, `2026-11-08T13:45:00Z`);
   - `origin`: sempre `"manual"` nesta rotina;
   - `source` e `note`: vendedor, se é marketplace, valor à vista/PIX e importação, quando houver.
3. Confira se a página ainda é **do mesmo produto**. URL antiga pode apontar para outro item.
4. Atualize `updated_at` com a verificação mais recente. Os testes E2E usam esse instante como relógio.
5. Rode `make check-prices`, `make test` e `make test-e2e`.
6. Publique, porque o catálogo faz parte da imagem: **só atualizar o arquivo não muda a produção.** Publicar exige a
   aprovação do proprietário e o CI verde (`docs/DEPLOY_RENDER.md`).
7. Confira `GET /health` no endereço público.

### Com o banco (M3, quando a produção usar `DATABASE_URL`)

Os passos 1 a 5 são os mesmos. No lugar dos passos 6 e 7, a coleta entra direto no banco, **sem novo deploy**:

```bash
DATABASE_URL='<produção>' make db-import
```

A API publica a mudança na próxima verificação com tráfego (até 60 s). A importação aplica as regras do ciclo de vida
(`montae_core::lifecycle`) e grava o histórico:

- preço igual não gera ponto; preço novo gera evento e ponto do dia;
- `in_stock: false` interrompe a linha do gráfico; a volta a retoma;
- oferta que saiu do arquivo vira `removed`, com o histórico preservado; voltar ao arquivo a traz de volta;
- `observed_at` igual ou mais antigo que o registrado no banco não muda nada; repetir a importação é seguro;
- **mesmo `observed_at` com outro preço ou estoque recusa a importação inteira.** Correção exige nova verificação, com
  a data dela (RF-42);
- `observed_at` no futuro recusa a importação inteira;
- `origin` diferente de `"manual"` numa verificação nova recusa a importação: preço de API ou feed oficial só entra pelo
  worker de coleta (`docs/process/WORKER.md`).

**Preço suspeito (limiar provisório, C-05 pendente):** queda de 50% ou mais, ou alta de 100% ou mais, em relação ao
último preço aceito da mesma oferta. A importação avisa, a oferta sai do catálogo publicado e das recomendações, e o
preço anterior continua registrado. Se o preço estiver certo, confirme com **mais duas verificações do mesmo preço, com
pelo menos 1 hora entre elas**, cada uma com o seu `observed_at` (RF-18). Na terceira, ele vira o novo normal. Uma
verificação com preço normal também encerra a suspeita.

Continue versionando `data/catalog.json` como registro da coleta. Para conferir o que o banco publica:
`DATABASE_URL='<produção>' make db-export`.

**Regras de coleta:** use só o que a loja permite. Nunca contorne bloqueio, CAPTCHA ou `robots.txt`. Não automatize a
Amazon sem decidir antes o uso da API oficial: as políticas do Programa de Associados restringem a exibição de preço
obtido fora dela. Não invente especificação: se a página não publica, deixe o campo ausente.

**Atenção antes de recoletar SSDs NVMe.** Hoje só a Amazon tem SSD NVMe com preço, e essas ofertas venceram. O motor
ainda não confere o armazenamento contra a placa-mãe (A-11, previsto para M11). Com um NVMe válido, ele poderia
recomendar o SSD numa placa sem slot M.2 NVMe e chamar a montagem de compatível. Antes de recoletar um NVMe, confira se
todas as placas com preço documentam slot M.2 NVMe, ou deixe o NVMe para depois de M11.

## Códigos de `make check-prices`

| Saída | Significado | O que fazer |
| --- | --- | --- |
| `0` | Nenhum preço vence em até 2 dias | Avaliar as ofertas listadas como indisponíveis |
| `2` | Há preço vencendo em até 2 dias | Coletar agora |
| `1` | Preço vencido, nenhum preço ou catálogo inválido | Coletar; o que venceu já saiu das recomendações |

Para simular uma data: `cargo run --manifest-path backend/Cargo.toml --bin montador-backend -- check-prices --at 2026-11-08T13:46:00Z`.

## Monitoramento

`GET /health` responde o estado publicado de verdade. **Não aponte um monitor que acesse o site a cada poucos
minutos**: isso mantém a instância gratuita acordada, e o Render trata como abuso. O alerta automático chega em M9. Até
lá, a verificação é `make check-prices` nesta rotina e uma consulta ao `/health` depois de publicar.

| Resposta | Significa |
| --- | --- |
| `503`, `"status":"unavailable"` | Catálogo ausente ou vazio |
| `200`, `"status":"degraded"` | Preço vencido ou nenhum preço; recomendações afetadas |
| `200`, `"status":"ok"`, `"state":"expiring"` | Preços vencem em até 2 dias |
| `200`, `"status":"ok"`, `"state":"current"` | Sem pendência de prazo; ver `unavailable` |

## Limite de carga

Medido em 01/11/2026 no binário release, em máquina local de 8 núcleos e sem nginx. O Render tem bem menos CPU, então
os tempos lá serão maiores.

| Pedidos simultâneos | Respostas | Pico de memória, com limite | Pico antes do limite |
| --- | --- | --- | --- |
| 32 | 32 × 200 | 82 MB | 510 MB |
| 64 | 36 × 200, 28 × 503 | 83 MB | 1.064 MB |
| 128 | 38 × 200, 90 × 503 | 84 MB | 1.550 MB |
| 256 | 51 × 200, 205 × 503 | 104 MB | Não medido |

O limite do nginx (2 pedidos/s por cliente, rajada de 10) foi validado em 02/11/2026 com
`tools/smoke-render-image.sh`: depois da rajada, 429 `RATE_LIMITED` para o mesmo cliente; outro cliente continua
recebendo 200.
