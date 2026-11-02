# Montaê — Pendências fora do frontend

Registradas na reconstrução do frontend (2026-10-31). O frontend funciona corretamente sem nenhuma delas:
onde falta suporte, a interface diz isso em vez de simular o recurso.

| Id | Pendência | Impacto hoje no produto | O que o frontend fará quando existir |
| --- | --- | --- | --- |
| B1 | Expor `limit_reached` e `generated_total` na resposta 200 de `POST /mount/recommend`. Hoje `limit_reached` só aparece no texto de `NO_CONFIG_MATCH`. | O usuário não sabe quando a busca foi truncada. "Como funciona" cita o limite de forma estática. | Avisar nos resultados que a busca parou no limite. |
| B2 | Suporte real a `must_use_existing`. Hoje responde `422 UNSUPPORTED_OPTION`. | Montagem por peças não é avaliada: a interface mostra "Compatibilidade não verificada. O motor ainda não avalia montagens manuais." | `postRecommend` já aceita `mustUseExisting`, e o erro já é tratado. Falta ligar a ponte da página de peças. |
| B3 | Revisar o limite de 50.000 combinações e a ordem de avaliação. | O limite termina dentro da segunda CPU do arquivo: das 106 CPUs do catálogo, só as duas primeiras são avaliadas, e a ordem do JSON decide o resultado. Medido em 2026-10-31: a R$ 3.000 as 15 recomendadas usam a primeira CPU; a R$ 10.000 as 912 recomendadas se dividem entre as duas. | Nenhuma mudança necessária. |
| B4 | Concluída: `MONTADOR_CORS_ORIGINS` acrescenta origens às de desenvolvimento. Ver `docs/DEPLOY_RENDER.md`. | Nenhum. | Definir `VITE_API_BASE` no build. |
| B5 | Manter os preços atualizados: rotina em `docs/process/ATUALIZACAO_PRECOS.md`. KaBuM! recoletada em 2026-11-01; os 11 preços da Amazon seguem de 2026-10-25 e vencem em 2026-11-24. **Falta nomear o responsável.** | Sem nova coleta, as recomendações param quando os preços da KaBuM! vencerem, em 2026-12-01. | Nenhuma mudança necessária. |
| B8 | Corrigir as fontes falsas do catálogo: dos 23 componentes com a frase "produto comercial verificável", 19 apontam para outro produto (teclado, geladeira, action figure) e 1 para outra variante. Nenhum tem preço. | A página do componente exibe esses links como origem, e as especificações não têm fonte válida. | Nenhuma mudança necessária. |
| B9 | Motor só usa a primeira GPU do arquivo (BE-02). `gpu-pcyes-rx550-4gb-edge` foi posta antes da `gpu-rx550-4gb`, esgotada, como medida provisória. Tratar na fase dois do `docs/ROADMAP.md`. | Uma GPU esgotada no topo do arquivo zera as recomendações. | Nenhuma mudança necessária. |
| B6 | Autorização ou licença das fotos comerciais. | As fotos foram movidas de `frontend/public/` para `assets/product-images-unlicensed/` e não entram no build. A interface usa ilustrações por categoria. | Com autorização comprovada, seguir o `README.md` dessa pasta. |
| B7 | Corrigir a documentação defasada. `README.md` e `docs/API_CONTRACT.md` dizem "35 componentes", e o catálogo tem 161. O contrato não documenta os campos `price_*` e `prices` do catálogo. `README.md` ainda diz que não há frontend. | Risco de decisão errada por quem lê só a documentação. O frontend lê os números da API. | Nenhuma mudança necessária. |

## Observações encontradas durante o trabalho

- **Dado inconsistente no catálogo:** `mb-asus-prime-b550m-a-wifi` tem socket `AM4` e plataforma `amd_am5`. O
  frontend exibe o dado como veio.
- **Cobertura de preço:** muitos componentes não têm preço, sobretudo CPUs. Esses itens aparecem como "Sem preço
  registrado." e deixam o custo indeterminado.
- **CPUs sem placa compatível:** há CPUs em sockets sem nenhuma placa-mãe no catálogo (LGA1150, LGA1151, LGA1155,
  LGA1356, LGA2011). Elas podem ser exploradas, mas não aparecem em recomendações.
- **Logo laranja com identidade cobre:** o logo original (`assets/logo.png`) é laranja e foi preservado sem
  alteração, como pede o design brief. A cor destoa levemente do cobre `#B87333`. Recolorir é decisão de marca.
- **Compressão em produção:** o backend não comprime respostas e o `vite preview` também não. O catálogo tem cerca
  de 150 KB sem compressão. O reverse proxy de produção deve aplicar gzip ou brotli.

## Ideias de produto que dependem de novos contratos

Salvar e compartilhar montagens com o servidor, contas, favoritos e comparação persistida (`/mount/compare` responde
`501`) exigem persistência no backend. Quantidade maior que 1 de RAM ou armazenamento exige mudança no motor. Links de
afiliado dependem de dados no catálogo e de decisão comercial. Cotação em tempo real e novas lojas dependem de coleta.
