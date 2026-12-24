# Montaê — Pendências fora do frontend

Registradas na reconstrução do frontend (2026-10-31). O frontend funciona corretamente sem nenhuma delas:
onde falta suporte, a interface diz isso em vez de simular o recurso.

| Id | Pendência | Impacto hoje no produto | O que o frontend fará quando existir |
| --- | --- | --- | --- |
| B1 | **Resolvido em 22/12/2026:** a resposta 200 de `POST /mount/recommend` traz `limit_reached`. O total gerado é a soma dos dois `total`. | Nenhum. | O aviso aparece na lista de montagens com ressalva. |
| B2 | **Resolvido em 21/12/2026:** `POST /api/v1/mount/check` avalia as peças da bancada, e `must_use_existing` em `recommend` completa a montagem mantendo as peças escolhidas. | Nenhum. | Nenhuma mudança necessária. |
| B3 | **Resolvido em M1 (C-12):** a busca percorre primeiro só peças recomendáveis, então o limite não decide pela ordem do arquivo quais CPUs e GPUs entram. Medido em 21/12/2026, no instante da última coleta: a R$ 3.000 as recomendadas usam as três CPUs que têm preço. | Nenhum para recomendações; `review_candidates` continua limitado. | Nenhuma mudança necessária. |
| B4 | Concluída: `MONTADOR_CORS_ORIGINS` acrescenta origens às de desenvolvimento. Ver `docs/DEPLOY_RENDER.md`. | Nenhum. | Definir `VITE_API_BASE` no build. |
| B5 | Manter os preços atualizados: rotina em `docs/process/ATUALIZACAO_PRECOS.md`. O workflow `atualizar-precos.yml` lê a KaBuM! duas vezes por semana e abre um PR; o `precos.yml` abre uma issue 10 dias antes do vencimento. A Terabyte bloqueia robôs e é conferida à mão. | Sem juntar o PR, as montagens ganham aviso com 7 dias e deixam de ser recomendadas com 30. | Juntar o PR de preços. |
| B8 | **Resolvido no catálogo ativo em 21/12/2026** (`e6c4c12`): as 23 peças com a frase "produto comercial verificável" foram para `data/catalog-archive.json`, que a aplicação não carrega. Conferido em 22/12/2026: nenhuma das 49 peças ativas tem a frase. | Nenhum. As fontes continuam erradas no arquivo morto. | Corrigir a fonte antes de trazer uma dessas peças de volta. |
| B9 | **Resolvido em M1 (C-12):** toda GPU é combinada com CPUs sem gráficos integrados. | Nenhum. | Nenhuma mudança necessária. |
| B6 | Autorização ou licença das fotos comerciais. | As fotos foram movidas de `frontend/public/` para `assets/product-images-unlicensed/` e não entram no build. A interface usa ilustrações por categoria. | Com autorização comprovada, seguir o `README.md` dessa pasta. |
| B7 | **Resolvido em 22/12/2026:** o `README.md` foi reescrito para o backend Rust e o frontend React, e os comandos citados foram executados. | Nenhum. | Nenhuma mudança necessária. |
| B10 | **Resolvido em 22/12/2026:** o Zalman ZM-T2 Plus foi corrigido para Micro-ATX e Mini-ITX, conforme o fabricante (F1). Nenhum gabinete ativo aceita ATX. | Nenhum. | Nenhuma mudança necessária. |
| B11 | **Resolvido em 22/12/2026:** a regra `cooler_case` compara a altura do cooler com o limite do gabinete (F2). O Redragon Rind não tem a altura identificada na ficha e fica como não confirmado. | Nenhum. | Nenhuma mudança necessária. |
| B12 | **Resolvido em 22/12/2026:** cada placa-mãe tem `cpu_support`, com BIOS mínima, fonte e data (F3). Soquete igual sem esse dado não confirma mais. | Nenhum. | O aviso aparece na folha, na bancada, na avaliação e nos guias. |
| B13 | **Resolvido em 22/12/2026:** `mb-machinist-pr9-x99` passou para `ram_slots: 4`, conforme o fabricante (F4). | Nenhum. | Nenhuma mudança necessária. |
| B14 | **Resolvido em 22/12/2026:** link com orçamento inválido, zero ou acima de R$ 1.000.000 explica o problema no campo. | Nenhum. | Nenhuma mudança necessária. |
| B15 | **Resolvido em 22/12/2026:** os textos de erro não citam mais backend, rota ou contrato; valor zero ou absurdo é recusado no campo; e, quando sobra dinheiro sem melhoria que compense, o resultado diz isso. | Nenhum. | Nenhuma mudança necessária. |
| B16 | **Resolvido em 22/12/2026:** o backend Python foi removido, com os testes e os comandos que só serviam a ele. Está no histórico do Git até `b388d1b`. | Nenhum. Para voltar atrás em produção, republique um commit anterior no Render. | Nenhuma mudança necessária. |
| B17 | O contrato não diz que as peças dentro de `configs` e `picks` vêm sem preço, por decisão do código (M2). | Quem usa a API precisa buscar os preços em `/catalog/components` e descobre isso sozinho. | Nenhuma mudança necessária. |
| B18 | **Comprimento da placa de vídeo resolvido em 22/12/2026:** a regra `gpu_case` compara `length_mm` com o limite do gabinete. A Vinik RX 580 e a PCYES RX 550 não têm medida confiável e geram um aviso com o limite. Falta o **comprimento da fonte**: nenhuma fonte tem a medida, e a ficha do QG200 na KaBuM! se contradiz (140 mm na tabela, 160 mm na descrição). | A pessoa precisa conferir a fonte na loja; as páginas dizem isso. | O aviso aparece na folha, na bancada, na avaliação e nos guias. |
| B20 | **Resolvido em 22/12/2026:** o cooler que vem na caixa (`included_cooler`) dispensa a compra de outro. Vale para o Ryzen 3 3200G, o Ryzen 5 7600 e o Core i3-12100. O Ryzen 5 5500 e o 8500G ficam de fora porque os anúncios da KaBuM! não incluem o cooler, embora a AMD o liste. | Nenhum. | O cooler aparece na folha, na bancada, na comparação e nos guias. |
| B21 | Placas Husky Nexus H610 e Gigabyte H610M K: o preço normal foi calculado pelo desconto exibido (PIX e 10x), não lido no detalhe do parcelamento. | Diferença de centavos. | Nenhuma mudança necessária. |
| B19 | Placas X99 sem lista de processadores aceitos. A regra já aceita a fonte `store`: falta uma placa cujo fabricante ou anúncio cite os modelos de Xeon. | Nenhum Xeon é recomendado desde 22/12/2026; as peças continuam no catálogo e na bancada como não confirmadas (`build_status: unconfirmed`), no fim da lista e com aviso. A MR9A Pro e a Aitek Delta foram para o arquivo. | Nenhuma mudança necessária: com `cpu_support`, a peça sobe na lista sozinha. |
| B30 | Kits com risco (22/12/2026, decisão do Lucas): o modo Econômico recomenda kits baratos com dúvida, sempre com o risco escrito. | Falta o tamanho das placas H61 e Jieshu X99, a altura do cooler do kit do i5-3470 e a BIOS estável da MSI para o 5500F. | Com o dado, tirar o risco e o `accepts` do kit em `data/catalog.json`. |

## Observações encontradas durante o trabalho

As quatro foram conferidas de novo em 22/12/2026:

- **Dado inconsistente no catálogo: resolvido no catálogo ativo.** `mb-asus-prime-b550m-a-wifi`, com socket `AM4` e
  plataforma `amd_am5`, está só no arquivo morto.
- **Cobertura de preço: resolvido.** As 49 peças ativas têm preço.
- **CPUs sem placa compatível: resolvido.** Todo socket de CPU do catálogo ativo tem placa-mãe.
- **Compressão em produção: resolvido.** `montae.onrender.com` responde o catálogo com `content-encoding: gzip`.

## Ideias de produto que dependem de novos contratos

Salvar e compartilhar montagens com o servidor, contas, favoritos e comparação persistida (`/mount/compare` responde
`501`) exigem persistência no backend. Quantidade maior que 1 de RAM ou armazenamento exige mudança no motor. Links de
afiliado dependem de dados no catálogo e de decisão comercial. Cotação em tempo real e novas lojas dependem de coleta.

## Depois do plano de 21/12/2026

- **Site estático:** criar no Render, conforme `docs/DEPLOY_ESTATICO.md`. O formato já é testado no E2E.
- **Domínio próprio:** depois dele, trocar `VITE_SITE_URL` e refazer `public/og.png`.
- **Peças baratas:** o menor PC recomendado custa R$ 1.695,70, com vídeo integrado e o cooler da caixa. As ofertas importadas entram por `tools/ofertas.py`.
- **Tamanho do catálogo:** as montagens confirmadas têm limite de 200 mil combinações, e em 22/12/2026, com R$ 15.000, são 25.632. Perto do limite, a resposta fica até 4 vezes mais lenta: aí vale descartar cedo peças dominadas (mesma função, mais caras).
- **Medição de visitas:** ligada em 23/12/2026 com o GoatCounter, sem cookie, em <https://lucaas-d3v.goatcounter.com>. No site estático, falta preencher `VITE_GOATCOUNTER`. Para saber qual divulgação funciona, use `utm_source`, `utm_medium` e `utm_campaign` nos links.
