# Montaê — Pendências fora do frontend

Atualizado em 04/11/2026, com M3 e M4 no branch (`docs/IMPLEMENTATION_PLAN.md`).

Registradas na reconstrução do frontend (2026-10-31). O frontend funciona corretamente sem nenhuma delas:
onde falta suporte, a interface diz isso em vez de simular o recurso.

| Id | Pendência | Impacto hoje no produto | O que o frontend fará quando existir |
| --- | --- | --- | --- |
| B1 | Expor `limit_reached` e `generated_total` na resposta 200 de `POST /mount/recommend`. Hoje `limit_reached` só aparece no texto de `NO_CONFIG_MATCH`. | O usuário não sabe quando a busca foi truncada. "Como funciona" cita o limite de forma estática. | Avisar nos resultados que a busca parou no limite. |
| B2 | Suporte real a `must_use_existing`. Hoje responde `422 UNSUPPORTED_OPTION`. | Montagem por peças não é avaliada: a interface mostra "Compatibilidade não verificada. O motor ainda não avalia montagens manuais." | `postRecommend` já aceita `mustUseExisting`, e o erro já é tratado. Falta ligar a ponte da página de peças. |
| B3 | ~~Revisar o limite de 50.000 combinações e a ordem de avaliação.~~ **Resolvido em M1 (C-12):** a busca percorre primeiro só peças recomendáveis, então o limite não decide pela ordem do arquivo quais CPUs e GPUs entram. Fica para M11 expor o corte na resposta 200 (A-03, B1). | Nenhum para recomendações; `review_candidates` continua limitado. | Nenhuma mudança necessária. |
| B4 | Concluída: `MONTADOR_CORS_ORIGINS` acrescenta origens às de desenvolvimento. Ver `docs/DEPLOY_RENDER.md`. | Nenhum. | Definir `VITE_API_BASE` no build. |
| B5 | Manter os preços atualizados: rotina em `docs/process/ATUALIZACAO_PRECOS.md`, **responsável Lucas**. Validade de 7 dias (C-02). A KaBuM! foi verificada em 01/11/2026 e vence em 08/11/2026; os 11 preços da Amazon, de 25/10/2026, venceram em 01/11/2026. | Sem nova coleta, as recomendações param em 08/11/2026. | Nenhuma mudança necessária. |
| B8 | Corrigir as fontes falsas do catálogo: dos 23 componentes com a frase "produto comercial verificável", 19 apontam para outro produto (teclado, geladeira, action figure) e 1 para outra variante. Nenhum tem preço. | A página do componente exibe esses links como origem, e as especificações não têm fonte válida. | Nenhuma mudança necessária. |
| B9 | ~~Motor só usa a primeira GPU do arquivo (BE-02).~~ **Resolvido em M1 (C-12):** toda GPU é combinada com CPUs sem gráficos integrados. | Nenhum. | Nenhuma mudança necessária. |
| B6 | Autorização ou licença das fotos comerciais. | As fotos foram movidas de `frontend/public/` para `assets/product-images-unlicensed/` e não entram no build. A interface usa ilustrações por categoria. | Com autorização comprovada, seguir o `README.md` dessa pasta. |
| B7 | ~~Corrigir a documentação defasada.~~ **Resolvido em M1:** contrato, README, deploy e rotina de preços refletem o catálogo de 163 componentes, a origem das ofertas e a validade de 7 dias. | Nenhum. | Nenhuma mudança necessária. |
| B10 | Regra de armazenamento × placa-mãe (A-11): SSD NVMe exige slot M.2 NVMe documentado. Previsto para M11. | **Risco latente:** hoje nenhum SSD NVMe tem preço válido. Se a Amazon for recoletada, o motor pode chamar de compatível um NVMe numa placa sem M.2 NVMe. A rotina de preços avisa. | Nenhuma mudança necessária. |
| B11 | Medição real de Neon × Supabase e escolha final do provedor (RF-73). Recomendação atual: Supabase Free. Depende de contas que só o proprietário cria: `docs/db/PROVEDOR_BANCO.md`, seção 5. | A produção não usa banco enquanto não houver provedor. | Nenhuma mudança necessária. |
| B12 | O CI (`.github/workflows/`) nunca rodou no GitHub: foi validado com actionlint e pela execução local dos mesmos comandos. Depende de enviar o branch, com autorização. | Sem CI no remoto, publicar continua sem portão automático. | Nenhuma mudança necessária. |
| B13 | Mostrar oferta suspensa, aguardando validação ou fora do catálogo com aviso (RF-81, RF-82). Hoje a API não publica essas ofertas, e a situação de cada uma só aparece no histórico (`status`, `status_reason`). | Nenhuma oferta inválida aparece como válida; o usuário só não vê o aviso. | Ler a situação da API (M13) e mostrar o aviso na lista de ofertas. |
| B14 | Gráfico do histórico de preços (RF-20, RF-24 a RF-26, RF-29, RF-30). A API está pronta: `GET /api/v1/catalog/components/{id}/price-history`. | Histórico só pela API. | Gráfico com filtros 7, 30, 90 dias e tudo, começando em 30, com a linha interrompida onde `price_cents` é `null` (M13). Avaliar se a dependência de gráfico se justifica. |
| B15 | Leitura incremental do catálogo pela API: hoje cada revisão nova recarrega o catálogo inteiro. | Nenhum com 163 componentes (cerca de 144 KB por carga). Com 5.000, o egress chegaria perto da cota de 5 GB/mês (`ARCHITECTURE.md`, seção 4). | Nenhuma mudança necessária. |
| B16 | Backup diário agendado, cifrado e fora do provedor, com alerta (M9). Procedimento pronto e ensaiado: `docs/db/OPERACAO_BANCO.md`, seção 5. Depende de o proprietário escolher onde guardar e cadastrar a credencial. | Sem ele, RF-21 depende de backup manual; no Supabase, ele também evita a pausa por inatividade. | Nenhuma mudança necessária. |
| B17 | Avisos ao usuário sobre preço suspeito, reativação e volta com preço diferente (RF-17, RF-19, RF-31). Os eventos já são gravados (`offer_events`). | Sem contas nem notificações (M12, C-08). | Central de notificações (M12). |
| B18 | Confirmar o limiar provisório de preço suspeito (C-05): queda de 50% ou alta de 100%; 3 verificações iguais, com 1 h entre elas, viram o novo normal. Configurável no worker (`MONTAE_SUSPECT_*`); cada suspeita guarda o preço de referência para medir falsos positivos. | Uma queda real de 50% exige duas verificações a mais antes de voltar às recomendações. | Nenhuma mudança necessária. |
| B19 | Validade de preço calculada também no frontend: `summarizePrices` usa `max_price_age_days` (7 dias) para todo preço. Um preço de API ou feed oficial vale 6 horas (RF-02). | Nenhum hoje: todo preço é de coleta manual. Com a primeira fonte oficial, a tela poderia chamar de atual um preço que o motor já considera vencido. | Ler a validade de cada oferta da API, sem recalcular a regra (M13). |
| B20 | Primeira fonte oficial de preços (M8). Nenhuma loja tem API ou feed verificado; candidatas: Amazon (Creators API), KaBuM! (feed da Awin, a confirmar) e Terabyte (API da Lomadee, a confirmar). Ver `docs/fontes/FONTES_E_AFILIADOS.md`. | Sem ela, o worker não coleta nada, e a coleta manual de C-02 continua. | Nenhuma mudança necessária. |
| B21 | Agendador do worker: Render Cron Job a cada hora (mínimo de US$ 1/mês), quando houver fonte. Contratação depende do proprietário. | Nenhum enquanto não houver fonte. | Nenhuma mudança necessária. |
| B22 | Mídia paga × programas de afiliados: a KaBuM! proíbe mídia paga em buscador, e a Amazon não comissiona compras vindas de anúncio pago ou impulsionado desde 14/04/2026 (C-11). | Afeta o plano de aquisição da diretriz de autonomia. | Nenhuma mudança necessária. |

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
