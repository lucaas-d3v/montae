# Montaê — Pendências fora do frontend

Registradas na reconstrução do frontend (2026-10-31). O frontend funciona corretamente sem nenhuma delas:
onde falta suporte, a interface diz isso em vez de simular o recurso.

| Id | Pendência | Impacto hoje no produto | O que o frontend fará quando existir |
| --- | --- | --- | --- |
| B1 | Expor `limit_reached` e `generated_total` na resposta 200 de `POST /mount/recommend`. Hoje `limit_reached` só aparece no texto de `NO_CONFIG_MATCH`. | O usuário não sabe quando a busca foi truncada. "Como funciona" cita o limite de forma estática. | Avisar nos resultados que a busca parou no limite. |
| B2 | **Resolvido em 21/12/2026:** `POST /api/v1/mount/check` avalia as peças da bancada, e `must_use_existing` em `recommend` completa a montagem mantendo as peças escolhidas. | Nenhum. | Nenhuma mudança necessária. |
| B3 | **Resolvido em M1 (C-12):** a busca percorre primeiro só peças recomendáveis, então o limite não decide pela ordem do arquivo quais CPUs e GPUs entram. Medido em 21/12/2026, no instante da última coleta: a R$ 3.000 as recomendadas usam as três CPUs que têm preço. | Nenhum para recomendações; `review_candidates` continua limitado. | Nenhuma mudança necessária. |
| B4 | Concluída: `MONTADOR_CORS_ORIGINS` acrescenta origens às de desenvolvimento. Ver `docs/DEPLOY_RENDER.md`. | Nenhum. | Definir `VITE_API_BASE` no build. |
| B5 | Manter os preços atualizados: rotina em `docs/process/ATUALIZACAO_PRECOS.md`. Os 50 preços ativos são de 2026-12-20. O workflow `precos.yml` abre uma issue 10 dias antes do vencimento. | Sem nova coleta, as montagens ganham o aviso a partir de 2026-12-27 e deixam de ser recomendadas a partir de 2027-01-19. | Nenhuma mudança necessária. |
| B8 | **Resolvido no catálogo ativo em 21/12/2026** (`e6c4c12`): as 23 peças com a frase "produto comercial verificável" foram para `data/catalog-archive.json`, que a aplicação não carrega. Conferido em 22/12/2026: nenhuma das 49 peças ativas tem a frase. | Nenhum. As fontes continuam erradas no arquivo morto. | Corrigir a fonte antes de trazer uma dessas peças de volta. |
| B9 | **Resolvido em M1 (C-12):** toda GPU é combinada com CPUs sem gráficos integrados. | Nenhum. | Nenhuma mudança necessária. |
| B6 | Autorização ou licença das fotos comerciais. | As fotos foram movidas de `frontend/public/` para `assets/product-images-unlicensed/` e não entram no build. A interface usa ilustrações por categoria. | Com autorização comprovada, seguir o `README.md` dessa pasta. |
| B7 | **Resolvido em 22/12/2026:** o `README.md` foi reescrito para o backend Rust e o frontend React, e os comandos citados foram executados. | Nenhum. | Nenhuma mudança necessária. |
| B10 | Gabinete Zalman ZM-T2 Plus com formato errado: o catálogo diz `ATX, Micro-ATX`, e o fabricante diz Micro-ATX e Mini-ITX (F1). | `/mount/check` confirma uma placa ATX que não cabe, e a ficha publicada mostra ATX. Fora das recomendações só porque está sem estoque. | Nenhuma mudança necessária. |
| B11 | Altura do cooler não é conferida (F2). O Keytime Edge aceita até 140 mm; o Hyper 212 tem 152 mm e o Redragon Rind, 157 mm. | **Afeta o que o site recomenda hoje:** de R$ 9.250 a R$ 15.000, a opção "Melhor" usa um cooler que não cabe. Em R$ 15.000, 1.656 das 4.176 montagens têm esse problema. | Mostrar o novo resultado da API. Até lá, a folha não deveria dizer sem ressalva que as peças "funcionam juntas". |
| B12 | BIOS mínima não é informada (F3). A ASUS valida o Ryzen 5 5500 na PRIME B550M-A desde a BIOS 2423. | A pessoa pode receber uma placa que não liga com o processador sem atualizar a BIOS. | Mostrar o aviso quando a API trouxer o dado. |
| B13 | `mb-machinist-pr9-x99` com `ram_slots: 8`; o fabricante informa 4 (F4). | Ficha errada. Sem efeito nas recomendações: a placa já fica fora por conflito de ficha. | Nenhuma mudança necessária. |
| B14 | Link com orçamento inválido abre a página sem explicar o problema (S1). | A pessoa vê o campo vazio, ou o último valor da sessão, sem saber que o link falhou. | Avisar que o valor do link não é válido. |
| B15 | Textos confusos (S2): "backend está em execução" na falha de rede, "Passa R$ 3.513,46 dos seus R$ 0" e nenhum aviso para valor absurdo, como R$ 999.999.999.999. | Confunde quem não é técnico. | Trocar os textos e avisar sobre valor fora do comum. |
| B16 | O backend Python não abre o catálogo desde `e6c4c12`: ele só lê `format_version` 1. `make rollback` e `make compare` falham, e 6 testes de `make test-py` também. | Não há rollback para o Python, ao contrário do que diz `docs/MIGRATION_RUST.md`. | Nenhuma mudança necessária. Decidir entre ensinar o formato 2 ao Python ou remover `app/`. |
| B17 | O contrato não diz que as peças dentro de `configs` e `picks` vêm sem preço, por decisão do código (M2). | Quem usa a API precisa buscar os preços em `/catalog/components` e descobre isso sozinho. | Nenhuma mudança necessária. |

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
- **Peças baratas:** o menor PC recomendado custa R$ 3.513,46. As ofertas importadas entram por `tools/ofertas.py`.
- **Medição de visitas:** escolher um serviço sem cookie e atualizar `/privacidade` no mesmo PR.
