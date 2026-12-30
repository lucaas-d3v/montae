# Atualização de preços

O workflow **Atualizar preços** lê a KaBuM! às segundas e quintas de manhã, testa tudo no branch `precos/automatico` e, se
os testes passarem e nenhum PC dos guias sumir ou mudar mais de 25%, **publica sozinho** o mesmo commit na `main`. Se algo
falhar, nada é publicado: fica um PR, ou uma issue com o link para abri-lo. Para voltar a decidir à mão, crie a variável
`PRECOS_AUTOMATICO` com o valor `nao` (Settings, Secrets and variables, Actions, Variables).
Se o job falhar na leitura, a loja recusou ou mudou a página: siga o passo a passo à mão.

| Item | Situação em 24/12/2026 |
| --- | --- |
| Preços da KaBuM! (59) | 58 lidos em 24/12/2026 com `tools/kabum.py` |
| Preços da Terabyte (13) | Vistos à mão até 22/12/2026. A loja bloqueia robôs: só dá para conferir abrindo a página |
| Fonte autorizada de preços | Decisão pendente (`docs/ROADMAP.md`, seção 12) |
| Janela de validade | Até 7 dias sem aviso; de 8 a 30 dias recomendável com aviso; acima de 30 dias não recomenda |

## Com que frequência

Pelo menos a cada 7 dias enquanto o site estiver no ar. Em 7 dias, de 25/10 a 01/11/2026, 5 de 24 ofertas da KaBuM!
esgotaram, entre elas a única placa de vídeo e o único gabinete com preço, e 10 de 24 mudaram de preço, com variação de
até 23%. **Olhar só o vencimento em 30 dias não basta.**

## KaBuM! no seu computador

```bash
python3 tools/kabum.py lote.json --todas --prontos   # lê as páginas, uma a cada 3 segundos
python3 tools/precos.py aplicar lote.json            # grava
```

O `robots.txt` da KaBuM! libera as páginas de produto. O programa se identifica e para na primeira recusa: se a loja
bloquear, não insista. O que ele não entende sai em "Para uma pessoa olhar": produto trocado, mudança acima de 30% e link de
um vendedor específico. Alta acima de 30% entra sozinha se a página repetir o valor na segunda leitura. Depois de conferir na loja uma mudança grande, rode de novo com `--aceitar ID`.
Siga para o passo 5 abaixo. O resto do passo a passo é para as outras lojas e para o que sobrou.

## Passo a passo

1. Rode `python3 tools/precos.py conferir --abrir`. Ele abre um anúncio por vez, pergunta o preço e grava data, estoque e
   nota a cada resposta. Começa pelas ofertas dos PCs recomendados nos guias, que sustentam o site: em 22/12/2026 eram 15
   das 73. Com `--todas`, continua no resto do catálogo. `python3 tools/precos.py listar` só mostra a fila.
   - **Preço normal:** o total no cartão, ou as parcelas, como `10x349,87`.
   - **PIX:** o valor à vista. Responda `0` se a loja não mostrar.
   - **`e`:** esgotado. O último preço fica guardado.
   - **`p` e `s`:** pular a oferta e sair. O que já foi conferido fica gravado.
   Quem confere várias páginas de uma vez, ou lê uma cópia guardada delas, grava com `python3 tools/precos.py aplicar lote.json`:
   cada oferta leva a data em que a página foi vista, e o lote é recusado se alguma for mais velha que o registro.
2. Confira se a página ainda é **do mesmo produto**. URL antiga pode apontar para outro item. Se não for, pule.
3. Se o vendedor mudou, ponha `"vendedor": "Nome"` no lote (vazio quer dizer a própria loja) ou corrija `note` e `sold_by` da oferta em `data/catalog.json`: a conferência página a página mantém os anteriores.
   `sold_by` é `store` quando a própria loja vende, `partner` quando é um parceiro dentro dela. Sem certeza, deixe sem.
4. Abra os PCs prontos de `data/pc-pronto.json`, corrija os preços e a data `observed_at`, e tire os que esgotaram.
5. Em `frontend/`, rode `bash scripts/capture-guides.sh`. Os testes de tela e o E2E usam o catálogo congelado de `frontend/test-data/` e não mudam com o preço.
6. Se `backend/tests/real_catalog.rs` reclamar da contagem de montagens, descubra por que ela mudou tanto antes de trocar o número.
7. Rode `make check-prices`, `make test`, `make test-f` e `make test-e2e`.
8. Publique, porque o catálogo faz parte da imagem. **Só atualizar o arquivo não muda a produção.**
9. Confira `GET /health` no endereço público.

**Regras de coleta:** use só o que a loja permite. Nunca contorne bloqueio, CAPTCHA ou `robots.txt`. **Não cadastre
preço da Amazon**, nem à mão nem por robô: sem a API oficial, as regras do Programa de Associados proíbem mostrá-lo, e o
carregador recusa o catálogo (`docs/AFFILIATES.md`). Não invente especificação: se a página não publica, deixe o campo ausente.

## Códigos de `make check-prices`

| Saída | Significado | O que fazer |
| --- | --- | --- |
| `0` | Nenhum preço vence em até 10 dias | Avaliar as ofertas listadas como indisponíveis |
| `2` | Há preço vencendo em até 10 dias | Coletar nestes 10 dias |
| `1` | Preço vencido, nenhum preço ou catálogo inválido | Coletar agora |

Para simular uma data: `cargo run --manifest-path backend/Cargo.toml -- check-prices --at 2026-11-24T20:00:01Z`.

## Monitoramento

`GET /health` responde o estado publicado de verdade. Nada alerta sozinho ainda: aponte um monitor externo para o
endereço público e alerte quando o corpo não contiver `"state":"current"`.

| Resposta | Significa |
| --- | --- |
| `503`, `"status":"unavailable"` | Catálogo ausente ou vazio |
| `200`, `"status":"degraded"` | Preço vencido ou nenhum preço; recomendações afetadas |
| `200`, `"status":"ok"`, `"state":"aging"` | Preços entre 8 e 30 dias; recomendados com aviso |
| `200`, `"status":"ok"`, `"state":"expiring"` | Preços vencem em até 10 dias |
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

## Depois de publicar

Confira uma vez, porque não foi possível validar localmente:

1. `docker compose up -d --build --wait` sobe sem erro. Isso valida o `frontend/nginx.conf` com o limite de requisições.
2. Depois de cerca de 12 `POST /api/v1/mount/recommend` seguidos, a resposta é `429` em JSON, com `RATE_LIMITED`, e outro
   cliente continua respondendo 200. Se **todos** os clientes receberem 429, o Render não está enviando
   `CF-Connecting-IP`: ajuste a chave em `frontend/nginx.conf`.
