# Auditoria independente — 2026-12-22

Testador: OpenCode (Muse) em cópia isolada `/tmp/montae-opencode2`, branch
`docs/auditoria` a partir de `origin/main` (`3d21607`). Nenhum código nem `data/`
foi alterado; esta auditoria só mexe neste arquivo, em `README.md` e em
`docs/BACKLOG.md`. Backend local subido com `MONTADOR_PORT=18200`
(`/health` → `ok`, 49 componentes, 50 preços, 9 indisponíveis).

Seções: 1 Motor · 2 Fichas · 3 Site · 4 Documentação · 5 Segunda conferência · 6 Ranking final.

> As seções 1 a 3 são o texto original do testador. A seção 5 repetiu cada achado e **corrige alguns deles**: onde
> houver diferença, vale a seção 5.

## 1. Motor (recomendação R$ 2.000–15.000, de 250 em 250)

Método: 53 orçamentos, um por vez (sequencial, sem paralelismo), cada resposta
validada por completo: todas as páginas de `configs` com
`config_page_size=100` conferidas contra `configs_pagination.total` (sem ids
duplicados nem faltantes), soma das peças usando o preço em destaque do
endpoint de catálogo, ordenação, `picks` e nota da montagem recalculada pela
fórmula de `docs/DESEMPENHO.md`/`picks.rs` a partir dos `performance_tier` de
`data/catalog.json` (a API não expõe tier nem nota — ver observação M2).

Resultados por critério (nenhum defeito confirmado):

| Critério | Resultado |
| --- | --- |
| Total = soma das peças e cabe no orçamento | OK nos 53 orçamentos. Em nenhum `configs` há `total_price_cents` ≠ soma dos preços em destaque, nem total > orçamento, nem `financial_status != within_budget`. |
| Opções da mais barata para a mais cara | OK. `configs` estritamente em ordem crescente de total (verificado página a página) e `picks` (cheapest ≤ balanced ≤ best) crescentes em todos os orçamentos com recomendação. |
| Nota da "melhor" nunca cai com mais dinheiro | OK. Nota recalculada: R$ 3.750→39, 4.000→51, 4.250→56, 6.000→75, 6.250→87, 6.500→92, 9.250→94, 9.750→95, 10.000→100 (máximo), estável até 15.000. O pick `best` também é sempre a maior nota entre todas as `configs` do orçamento e, em empate, a mais barata; `balanced` confere em conferência pontual (6.000, 9.750, 15.000) e `cheapest` é a primeira config. |
| Nenhuma peça esgotada, vencida ou incompatível recomendada | OK. Nenhuma peça de nenhum `configs`/`picks` está indisponível (`price_in_stock=false`), vencida (`stale`) ou com `spec_conflicts`; `compatibility=confirmed`, `psu_adequacy ∈ {adequate_by_model, confirmed}` e nenhum check `incompatible` nas recomendadas. Amostra de `review_candidates` também sem `incompatible`. |

- Sem recomendação de R$ 2.000 a 3.500 (200 com `configs: []`,
  `cheapest_available.total_price_cents = 351346` = R$ 3.513,46); primeira
  recomendação em R$ 3.750 (60 configs). Borda exata: orçamento R$ 3.513,45 →
  0 configs; R$ 3.513,46 → 1 config (só `cheapest`). Orçamento 0 → 200 sem
  configs; negativo → `422 VALIDATION_ERROR`.
- Determinismo: duas chamadas idênticas (R$ 5.000) devolveram picks e primeira
  página idênticos.
- Quantidades: R$ 4.000→208, 6.000→1.390, 10.000→4.115, 11.000+→4.176 configs
  (teto). Em todos os orçamentos `configs + review_candidates = 50.000`.

Observações (não são defeitos confirmados nos critérios acima):

- **M1 (já é o B1) — busca truncada sem aviso na resposta.** Passos: chamar
  `POST /api/v1/mount/recommend` com qualquer orçamento de R$ 2.000–15.000.
  Esperado: campo que avise truncamento (o contrato/BACKLOG B1 prevê
  `limit_reached`/`generated_total`). Obtido: resposta 200 sem esses campos
  (chaves: `picks, cheapest_available, configs, configs_pagination,
  review_candidates, review_candidates_pagination, explanation`) embora
  `configs+review = 50.000` = `DEFAULT_MAX_COMBOS` em 100% dos orçamentos.
  Arquivo provável: `backend/crates/core/src/mounting/generator.rs` (constante
  50_000) e o DTO de resposta em `backend/src/api/` (só há log de `limit` em
  `recommend.rs`). Severidade baixa: pelo B3 a busca percorre primeiro peças
  recomendáveis; o truncamento visível é sobre `review_candidates`.
- **M2 — API não expõe nota/tier nem preço dentro da montagem.** Passos:
  `GET /api/v1/catalog/components` ou um pick de `recommend`: nenhum componente
  traz `performance_tier`/`performance_basis`, e dentro de `configs`/`picks`
  todos os componentes vêm com `price_cents: null`, `price_id: null`,
  `prices: []` (preço só no endpoint de catálogo). Esperado (leitura do
  contrato, que mostra `"cpu": { "...": "Component" }`): dá para conferir a
  soma e a nota só com a resposta. Obtido: conferência externa exige cruzar
  com o catálogo. É intencional no código (`ComponentOut::without_prices`,
  `backend/src/api/dto.rs:131` — "sem preços por componente, como no contrato
  atual"), mas o contrato não diz isso: vira dúvida para consumidor novo da
  API. Severidade baixa (documentação de contrato), suspeita — não defeito de
  motor.

## 2. Fichas (49 peças de `data/catalog.json` × site do fabricante)

Conferidos, conforme o tipo: socket, tipo de memória, consumo/TDP/potência,
vídeo integrado, formato e potência. "Confere" = o campo do catálogo bate com
a fonte oficial; "não confirmado" = não achei página oficial do fabricante
acessível com o dado (anúncio de loja não conta como fonte oficial).

### Defeitos confirmados

#### F1 — Alto: gabinete Zalman ZM-T2 Plus não aceita placa ATX (catálogo diz que aceita)

- Passos: `POST /api/v1/mount/check` com
  `cpu-intel-xeon-e5-2650-v4, mb-oracyn-vortex-plus-x99 (ATX), case-zalman-zm-t2-plus, cooler-redragon-rind-cc-1054, ram-atermiter-22-01-16gb-ecc-reg, ssd-s3-plus-s3ssdc120, gpu-rx550-4gb, psu-duex-dx-500fse-plus`.
- Esperado: `case` = `incompatible` — a Zalman oficial diz
  "Motherboard Support: Micro ATX / Mini ITX" (sem ATX).
- Obtido: `compatibility: "confirmed"`, check `case_form_match` confirmado.
- Causa: `data/catalog.json` registra `form_factor: "ATX, Micro-ATX"` para
  `case-zalman-zm-t2-plus` (e omite Mini-ITX). Hoje nenhuma recomendação usa
  esse gabinete porque o preço está indisponível (`in_stock: false`); se o
  estoque voltar, o motor passa a montar PC ATX fisicamente impossível.
- Fonte: https://www.zalman.com/EN/Product/ProductDetail.do?productSeq=277
- Arquivo provável: `data/catalog.json` (campo `form_factor` do Zalman).

#### F2 — Alto: cooler alto recomendado dentro do Keytime Edge (não cabe)

- Passos: `POST /api/v1/mount/recommend` orçamento R$ 15.000 e filtrar
  `case-keytime-edge` + `cooler-cm-hyper-212-spectrum-v3`; ou
  `POST /mount/check` com Ryzen 5 5500 + MSI A520M-A PRO + Keytime Edge +
  Hyper 212 + resto da montagem mais barata.
- Esperado: incompatível/aviso — o Keytime Edge oficial aceita cooler de até
  **140 mm**; o Hyper 212 Spectrum V3 tem **152 mm** (está no catálogo) e o
  Redragon Rind tem **157 mm** (oficial).
- Obtido: `compatibility: "confirmed"` nos dois casos. Em R$ 15.000, das
  2.088 configurações com Keytime Edge, **1.656** usam cooler de 152/157 mm
  (576 Hyper 212 + 1.080 Redragon) — todas "recomendadas".
- Causa: o catálogo não guarda altura máxima de cooler dos gabinetes (nem
  altura do Redragon) e o motor só compara formato de placa-mãeXgabinete — a
  limitação está escrita no README ("ainda não valida dimensões físicas"),
  mas a API/site exibem "confirmado" sem ressalva.
- Fontes: https://www.keytime.com.br/produtos/edge/kty045 (GPU máx. 260 mm,
  cooler máx. 140 mm) · https://www.coolermaster.com/en-global/products/hyper-212-spectrum-v3.html ·
  https://www.redragon.store/cooler-redragon-rgb-preto-modelo-cc-1054-rgb (157 mm)
- Arquivo provável: `data/catalog.json` (gabinetes/cooler sem altura) +
  regra de compatibilidade de gabinete no motor (`backend/crates/core/src/compatibility/`).
  Atenuante: a página `/como-funciona` avisa "Não conferimos o tamanho da
  placa de vídeo e do cooler... Olhe essas medidas na página da loja" — mas o
  aviso não está na tela da montagem, que afirma "As fichas das peças
  confirmam que elas funcionam juntas".

#### F3 — Médio: placa-mãe × CPU "confirmado" sem checar versão de BIOS

As três placas AMD do catálogo exigem BIOS mínima para as CPUs que o site
combina com elas; o catálogo não tem campo de BIOS e a compatibilidade é só
por socket:

| Par | Exigência oficial |
| --- | --- |
| MSI A520M-A PRO + Ryzen 5 5500 | Painel de CPU da MSI: validado na BIOS `7C96v19`. Placa sem botão Flash BIOS — com BIOS de fábrica antiga, não dá vídeo e a atualização exige uma CPU já suportada. |
| ASUS PRIME B550M-A + Ryzen 5 5500 | Lista oficial ASUS: "Validated since BIOS 2423". |
| MSI PRO B650M-B + Ryzen 5 8500G | BIOS com AGESA 1.0.8.0 ("Support AMD Ryzen 8000-series CPU", página de suporte MSI); a AMD avisa que atualização pode ser necessária para Ryzen 8000 em chipsets série 600. Com Ryzen 5 7600 (série 7000), não confirmado (não acessei a versão exata no painel MSI). |

- Esperado: aviso "pode exigir atualização de BIOS" ou dado de BIOS no
  catálogo. Obtido: `POST /mount/check` e as recomendações tratam os três
  pares como `confirmed` puro (o `cheapest` de toda a varredura é
  5500 + A520M-A PRO). Em estoque novo (2026) a BIOS de fábrica provavelmente
  já é suficiente — o defeito é a ausência de qualquer ressalva para estoque
  antigo/recondicionado, não a certeza de falha.
- Fontes: https://www.msi.com/Motherboard/A520M-A-PRO/Specification ·
  https://www.asus.com/motherboards-components/motherboards/prime/prime-b550m-a/helpdesk_cpu?model2Name=PRIME-B550M-A ·
  https://www.msi.com/Motherboard/PRO-B650M-B/support ·
  https://www.amd.com/en/products/processors/chipsets/am5.html
- Arquivo provável: regra CPU×placa-mãe do motor + `data/catalog.json` (sem campo de BIOS).
- X99 (Machinist/Oracyn/etc. + Xeon v3/v4): as páginas oficiais listam suporte
  a v3/v4 sem matriz de BIOS — **não confirmado** se alguma revisão exige
  atualização; o risco é menor porque as placas atuais já nascem atualizadas.

#### F4 — Baixo: Machinist PR9 X99 com slots de RAM errados no catálogo

- Catálogo: `mb-machinist-pr9-x99` com `ram_slots: 8`.
- Oficial (fabricante JUXIESHI/Machinist): 4 slots DDR4, máx. 128 GB (4×32).
- Impacto hoje: nenhum prático (a peça está fora das recomendações por
  `spec_conflicts` de formato, e montagens usam 1 módulo), mas a ficha está
  errada. Fonte: https://www.juxieshi.com.cn/en/product/131.html

### Tabela das 49 peças

| Peça | Veredito (campos conferidos) | Fonte oficial |
| --- | --- | --- |
| cpu-intel-xeon-e5-2650-v4 | Confere: LGA2011-3, DDR4, TDP 105 W, sem vídeo integrado | https://www.intel.com/content/www/us/en/products/sku/91767/specifications.html |
| cpu-intel-xeon-e5-2620-v3 | Confere: LGA2011-3, DDR4, TDP 85 W, sem vídeo | https://www.intel.com/content/www/us/en/products/sku/83352/specifications.html |
| cpu-intel-xeon-e5-2637-v4 | Confere: LGA2011-3, DDR4, TDP 135 W, sem vídeo | https://www.intel.com/content/www/us/en/products/sku/92983/specifications.html |
| cpu-amd-ryzen-5-5500 | Confere: AM4, DDR4, TDP 65 W, "Discrete Graphics Card Required" (sem vídeo) | https://www.amd.com/en/support/downloads/drivers.html/processors/ryzen/ryzen-5000-series/amd-ryzen-5-5500.html |
| cpu-amd-ryzen-5-7600 | Confere: AM5, DDR5, TDP 65 W, Radeon Graphics integrado | https://www.amd.com/en/products/processors/desktops/ryzen/7000-series/amd-ryzen-5-7600.html |
| cpu-amd-ryzen-5-8500g | Confere: AM5, DDR5, TDP 65 W, Radeon 740M integrado | https://www.amd.com/en/products/processors/desktops/ryzen/8000-series/amd-ryzen-5-8500g.html |
| mb-msi-a520m-a-pro | Confere: AM4/A520, DDR4, Micro-ATX (BIOS: ver F3) | https://www.msi.com/Motherboard/A520M-A-PRO/Specification |
| mb-asus-prime-b550m-a | Confere: AM4/B550, DDR4, Micro-ATX (BIOS: ver F3) | https://www.asus.com/motherboards-components/motherboards/prime/prime-b550m-a/techspec/ |
| mb-msi-pro-b650m-b | Confere: AM5/B650, DDR5, Micro-ATX (BIOS: ver F3) | https://www.msi.com/Motherboard/PRO-B650M-B/Specification |
| mb-machinist-mr9a-pro | Confere: LGA2011-3, DDR4. Formato ATX oficial **ausente** no catálogo (omissão conservadora) | https://www.juxieshi.com.cn/en/product/128.html |
| mb-machinist-pr9-x99 | Socket/DDR4 conferem; **slots errados (F4)**; formato: oficial Micro-ATX (catálogo omite por conflito registrado) | https://www.juxieshi.com.cn/en/product/131.html |
| mb-machinist-x99-pr9-amazon | Mesma PR9: socket/DDR4 conferem; formato/slots ausentes no catálogo (oficial: Micro-ATX, 4 slots) | https://www.juxieshi.com.cn/en/product/131.html |
| mb-shangzhaoyuan-x99-pr9 | Socket/DDR4 conferem (mesma plataforma PR9); formato ausente no catálogo. Marca/alias: **não confirmado** se é a mesma placa | https://www.juxieshi.com.cn/en/product/131.html |
| mb-oracyn-vortex-plus-x99 | Confere: LGA2011-3, DDR4, ATX. `ecc_support: registered` — **não confirmado** (só o modelo Dual consta ECC/REG na página oficial) | https://oracyn.com.br/placa-mae |
| mb-aitek-delta-x99 | **Não confirmado** (sem página oficial do fabricante localizada) | — |
| mb-revenger-g-x99c-50v4 | **Não confirmado** (sem site oficial localizado; varejo bate com o catálogo) | — |
| mb-x99h-b85-4x-ddr4-reg-ecc | **Não confirmado** como fabricante único (placa genérica revendida por várias marcas; varejo indica 4 slots DDR4 ECC/REG e formato Micro-ATX ausente no catálogo) | — |
| ram-kingston-kvr32n22s8-16 | Confere: DDR4 3200, UDIMM não-ECC | https://www.kingston.com/dataSheets/KVR32N22S8_16.pdf |
| ram-kingston-kvr32n22s8-8 | Confere: DDR4 3200 não-ECC (catálogo diz "DIMM", oficial UDIMM) | https://www.kingston.com/en/memory/client/ddr4-3200mts-non_ecc-unbuffered-dimm |
| ram-kingston-fury-beast-kf432c16bb-8 | Confere: DDR4 3200 CL16, não-ECC | https://www.kingston.com/datasheets/KF432C16BB_8.pdf |
| ram-kingston-fury-beast-kf556c40bb-16 | Confere: DDR5 5600 CL40. `ecc_type`/`form_factor` ausentes no catálogo (oficial: não-ECC, UDIMM) | https://www.kingston.com/datasheets/KF556C40BB-16.pdf |
| ram-lexar-ld4au008g-b3200gsst | Confere: DDR4 3200 UDIMM CL22; ECC não consta no catálogo nem na página oficial | https://americas.lexar.com/product/lexar-ddr4-3200-udimm-desktop-memory |
| ram-sgmax-sgm16gl2666cl21d / ram-sgmax-sgm8gl2666l21d | **Não confirmado** (sem site oficial do fabricante localizado) | — |
| ram-atermiter-22-01-16gb-ecc-reg | **Não confirmado** (sem site oficial localizado; varejo: DDR4 REG RDIMM 2400) | — |
| ram-ecc-reg-16gb-ddr4-2133 | **Não confirmado** (peça genérica, sem marca identificável) | — |
| ssd-sandisk-sdssda-480g-g26 | Confere: 480 GB, SATA III, 2.5" | https://shop.sandisk.com/products/ssd/internal-ssd/sandisk-ssd-plus-sata-iii-ssd?sku=SDSSDA-480G-G26 |
| ssd-kingston-sa400s37-480g | Confere: 480 GB, SATA Rev. 3.0, 2.5" | https://www.kingston.com/en/ssd/a400-solid-state-drive |
| ssd-wd-green-wds240g3g0a | Confere: 240 GB, SATA III, 2.5"/7 mm | https://documents.westerndigital.com/content/dam/doc-library/en_us/assets/public/western-digital/product/internal-drives/wd-green-ssd/product-brief-wd-green-sata-ssd.pdf |
| ssd-wd-green-sn3000-500 | Confere: PCIe Gen4 x4, M.2 2280 | https://documents.sandisk.com/content/dam/asset-library/en_us/assets/public/sandisk/product/internal-drives/wd-green-ssd/data-sheet-wd-green-sn3000-nvme-ssd.pdf |
| ssd-kingston-nv3-500 | Confere: PCIe 4.0 x4 NVMe, M.2 2280 | https://www.kingston.com/en/ssd/nv3-nvme-pcie-ssd |
| ssd-sgmax-sgm480st / ssd-s3-plus-s3ssdc120 / ssd-prodrive-prosata301-240g | **Não confirmado** (sem ficha oficial acessível localizada; varejo bate com formato/interface do catálogo) | — |
| psu-duex-dx-500fse-plus | Confere: 500 W, 80 Plus Bronze, PFC ativo | https://www.duex.com.br/produtos/fonte-de-alimentacao/fonte-de-alimentacao-dx-500fsex-500w |
| psu-msi-mag-a600dn | Confere: 600 W, 80 Plus (White/Standard) | https://www.msi.com/Power-Supply/MAG-A600DN/Specification |
| psu-corsair-cx650 | Confere: 650 W contínuos, Bronze | https://www.corsair.com/us/en/p/psu/cp-9020278-na/cx-series-cx650-650-watt-80-plus-bronze-atx-power-supply-cp-9020278-na |
| psu-gigabyte-p650g-pg5 | Confere: 650 W, Gold | https://www.gigabyte.com/Power-Supply/GP-P650G-PG5/sp |
| psu-gamemax-gs600 | Confere: 600 W, 80 Plus White | https://www.gamemax-br.com/produto/GS600 |
| gpu-rx550-4gb (Afox) | Confere consumo: 50 W típico (AMD); loja oficial Afox confirma o modelo PCIe 3.0 GDDR5 | https://www.amd.com/en/support/graphics/radeon-500-series/radeon-rx-500-series/radeon-rx-550 · http://www.afox-corp.com/show-51-643-1.html |
| gpu-husky-alpha-rx580-8gb | Consumo 185 W confere pela referência AMD; página oficial Husky **não confirmada** | https://www.amd.com/en/support/graphics/radeon-500-series/radeon-rx-500-series/radeon-rx-580 |
| gpu-husky-alpha-rtx3060-12gb | Consumo 170 W confere pela referência NVIDIA; oficial Husky **não confirmado** | https://www.nvidia.com/en-us/geforce/graphics-cards/30-series/rtx-3060-3060ti |
| gpu-pcyes-rtx4060-8gb | Confere: 115 W, PCIe 4.0 x8, 216 mm | https://www.pcyes.com.br/gpu-rtx-4060-gddr-6-8-gb-128-bits-full-size-dual-fan-pvr-40608-gr-6-df-2 |
| cooler-redragon-rind-cc-1054 | Confere: sockets e 180 W; altura 157 mm **ausente** no catálogo (ver F2) | https://www.redragon.store/cooler-redragon-rgb-preto-modelo-cc-1054-rgb |
| cooler-cm-hyper-212-spectrum-v3 | Sockets conferem para as CPUs do catálogo; catálogo omite `cooling_capacity_watts` (oficial: plataforma 200 W) e LGA1851 — sem efeito prático hoje | https://www.coolermaster.com/en-global/cpu-compatibility.html |
| cooler-brazilpc-cl-823 | Confere: sockets (sem AM5) e TDP 65 W no site oficial BR | https://www.brazilpc.com.br/cooler-brazilpc-cl--823-65w-para-intel-e-amd |
| case-zalman-zm-t2-plus | **ERRADO (F1)**: catálogo "ATX, Micro-ATX"; oficial só Micro-ATX/Mini-ITX | https://www.zalman.com/EN/Product/ProductDetail.do?productSeq=277 |
| case-keytime-edge | Confere formato/GPU máx. 260 mm; altura máx. de cooler 140 mm **ausente** no catálogo (ver F2) | https://www.keytime.com.br/produtos/edge/kty045 |
| case-squad-qg200 | Formato confere no varejo (Micro-ATX/Mini-ITX); site oficial do fabricante **não confirmado** | — |

## 3. Site publicado (`https://montae.onrender.com`, 390 px e 1366 px)

Percurso de leigo com Playwright (Chromium), nas duas larguras. Sem overflow
horizontal em nenhuma tela (`scrollWidth` ≤ viewport). Prints feitos em
`.playwright-mcp/audit-390-home.png`, `audit-390-huge.png` e
`audit-1366-orcamento.png` durante a sessão (arquivos temporários do
navegador, não versionados).

| Caso | Resultado |
| --- | --- |
| Valor vazio | Botão "Montar meu PC" não navega; erro claro "Informe um valor em reais, como 3000, 3.000 ou 3.000,00." e foco permanece no campo. OK. |
| Zero | Navega para `?orcamento=0`; explica "Com R$ 0 ainda não dá… o PC completo mais barato… custa R$ 3.513,46" e mostra essa montagem. Vide textos confusos abaixo. |
| Letra (`abc`, inclusive digitando no teclado físico) | Mesma mensagem do vazio, sem navegar. OK. |
| Valor enorme (`999999999999`) | Aceito sem aviso; mostra as 4.176 montagens e o mesmo "Melhor" de R$ 9.943,05 da varredura. Sem teto nem confirmação — erro de digitação com zeros a mais passa despercebido (baixo). |
| Voltar | Volta à home **mantendo** `0,00` digitado, sem erro. OK. |
| Recarregar / link compartilhado (`?orcamento=500000`) | Recarrega já mostrando R$ 5.000,00 e os resultados (o estado vai na URL). OK. |
| Link compartilhado inválido (`orcamento=abc`, `-100`, `5000.5`, gigante, vazio) | **Silenciosamente troca para R$ 5.000,00** (o padrão da página), sem aviso de que o link não valeu. Quem recebe um link quebrado acredita que o remetente pediu R$ 5.000. Ver S1. |
| Só teclado | Ordem de Tab lógica (Pular para o conteúdo → navegação → campo → botão → atalhos), anel de foco laranja visível (box-shadow), Enter no campo monta. Após montar, o foco vai para o `main`. OK. |
| Internet lenta (API atrasada 6 s via interceptação) | Botão vira "Montando…" e os resultados chegam ao fim do atraso. OK. |
| API fora do ar (interceptação abortando) | Alerta com "Tentar novamente". Texto tem jargão (S2). |

### Problemas de site

- **S1 (baixo) — link inválido vira R$ 5.000 sem aviso.** Passos: abrir
  `https://montae.onrender.com/montar/orcamento?orcamento=abc`. Esperado:
  mensagem de link inválido ou campo vazio. Obtido: campo preenchido com
  `5.000,00` e resultados de R$ 5.000, URL continuando com `orcamento=abc`.
  Arquivo provável: leitura do parâmetro em `frontend/src/pages/` (página de
  orçamento) / `frontend/src/lib/` (parse de URL).
- **S2 (baixo) — textos confusos para leigo.** (a) Falha de rede: "Verifique
  sua conexão ou se o backend está em execução" — usuário final não tem
  backend local; (b) orçamento zero: "Passa R$ 3.513,46 dos seus R$ 0."
  (concordância/esperado "ultrapassa em"); (c) nota de PIX em toda montagem:
  "No PIX, entram pelo preço normal, porque a loja não informa outro:
  fonte." — o "fonte" final (citação da fonte) lê-se como palavra solta;
  (d) catálogo do Zalman: "Inclui fonte Não" sem dois-pontos; (e) cartões de
  resumo arredondam o total ("R$ 3.513") e o detalhe mostra centavos
  (R$ 3.513,46) — diferença de R$ 1 sem explicação.
- **S3 (baixo, o mesmo F1 no site)** — o catálogo publicado exibe para o
  Zalman T2 Plus "Formato ATX, Micro-ATX" (probe em `/catalogo?tipo=case`),
  ou seja, a ficha errada também é a interface.

Nada mais encontrado nesta etapa: console sem erros, 1366 px com bancada
lateral íntegra e 390 px sem cortes nos casos testados.

## 4. Documentação

- **README:** descrevia só o backend, dizia que não há frontend, citava `format_version: 1` e contagens de 2026-11-01, e
  não listava `/mount/check`. Foi reescrito, e cada comando citado foi executado nesta pasta.
- **BACKLOG:** B7, B8 e as quatro observações antigas estavam resolvidos ou defasados. Foram atualizados com a prova, e
  os defeitos daqui entraram como B10 a B17.
- **Achado novo, D1 (médio): o rollback para o Python não funciona.** `make rollback` termina com
  `CatalogLoadError: unsupported catalog format_version 2; supported version is 1`. `make compare` para no mesmo erro, e
  `make test-py` tem 187 testes que passam e 6 que falham. O catálogo mudou de formato em `e6c4c12`, em 2026-12-21.
  `docs/MIGRATION_RUST.md` ainda afirma que o rollback funciona. **Resolvido depois:** o Python e esse documento foram
  removidos (B16).

| Comando | Resultado em 2026-12-22 |
| --- | --- |
| `make install`, `make build`, `make build-b` | Passaram |
| `make run`, `run-b`, `run-f`, `run-b-release` | Subiram e responderam 200; o processo na porta foi conferido |
| `make check-prices` | Passou: 50 preços, 0 vencidos, 9 indisponíveis |
| `make test` | 303 passaram |
| `make test-f` | 312 passaram |
| `make lint`, `npm run typecheck` | Passaram |
| `make test-e2e` | 117 passaram |
| `make install-py` | Passou |
| `make rollback`, `make compare`, `make test-py` | **Falharam** (D1) |
| `make lint-py` | **Falhou:** 45 avisos do ruff. Não é citado no README |
| `make audit` | Não rodou: `cargo-audit` não está instalado. Não é citado no README |
| `docker compose` | Só `config` foi validado: o daemon estava desligado |

## 5. Segunda conferência

Outro agente repetiu os achados em 2026-12-22: API local com o código desta branch, site publicado em navegador sem
sessão anterior e páginas dos fabricantes.

| Id | Veredito | Prova |
| --- | --- | --- |
| F1 | **Confirmado** | `/mount/check` com as oito peças responde `confirmed` e `case_form_match`. A Zalman informa "Micro ATX / Mini ITX". Nenhuma das 4.176 recomendadas em R$ 15.000 usa o gabinete, que está sem estoque. |
| F2 | **Confirmado, mais grave que o descrito** | Contagem repetida: 2.088 montagens com o Keytime, 1.656 com cooler alto (576 + 1.080). Além disso, nos 24 orçamentos de R$ 9.250 a R$ 15.000, de 250 em 250, a opção "Melhor" usa o Hyper 212 nesse gabinete. Keytime: "Air cooler máximo 140 mm". Cooler Master: 152 mm. |
| F3 | **Confirmado em parte** | Os três pares respondem `confirmed` sem ressalva. A ASUS lista o Ryzen 5 5500 desde a BIOS 2423. As exigências da MSI e da AMD **não foram confirmadas**: a MSI respondeu 403 e a AMD não respondeu. |
| F4 | **Confirmado** | Catálogo com 8 slots; o fabricante informa "DDR4 x4" e 128 GB no máximo. Sem efeito nas recomendações. |
| S1 | **Não confirmado como descrito** | Em navegador limpo, `abc`, `-100`, `5000.5`, vazio e número gigante deixam o campo **vazio**, sem consulta e sem resultados. O `5.000,00` só aparece quando a mesma sessão já tinha pedido R$ 5.000, e mesmo assim sem resultados. O que sobra é a falta de aviso (baixo). |
| S2a | **Confirmado** | "Verifique sua conexão ou se o backend está em execução e tente novamente." |
| S2b | **Confirmado** | "Passa R$ 3.513,46 dos seus R$ 0." |
| S2c | **Não confirmado** | "fonte" não é citação solta: é a peça sem preço no PIX. Em R$ 5.000 a frase termina com "armazenamento, fonte". |
| S2d | **Exagerado** | O rótulo "Inclui fonte" e o valor têm cor e tamanho diferentes, como todas as outras linhas da ficha. O dois-pontos falta só no texto puro. |
| S2e | **Exagerado** | As abas arredondam para o real mais próximo (R$ 4.194,52 vira R$ 4.195), e o valor exato aparece na folha logo abaixo. |
| S3 | **Confirmado** | A ficha publicada do Zalman mostra "ATX, Micro-ATX". É o mesmo defeito do F1. |
| Valor enorme | **Confirmado** | R$ 999.999.999.999 é aceito sem aviso. |
| M1 | **Confirmado** | Nos 53 orçamentos, recomendadas e em revisão somam 50.000. É o B1. |
| M2 | **Confirmado como falha do contrato** | O código omite os preços de propósito, e `docs/API_CONTRACT.md` não diz isso. |

Ressalvas:

- A Redragon informa "130 x 135 x 157 mm" sem dizer qual medida é a altura. Os 157 mm são a leitura mais provável, não um
  dado explícito.
- O F2 diz que a tela da montagem não avisa sobre tamanho. A folha não avisa, mas a bancada mostra "Não conferimos o
  tamanho das peças".
- A tabela das 49 peças não foi refeita. Só as fichas citadas em F1 a F4 foram conferidas de novo.

## 6. Ranking final

| Ordem | Achado | Gravidade | Backlog |
| --- | --- | --- | --- |
| 1 | F2: cooler que não cabe na opção "Melhor" | Alta | B11 |
| 2 | F1 e S3: gabinete Zalman aceita ATX só no catálogo | Alta se voltar ao estoque; hoje média | B10 |
| 3 | D1: rollback para o Python quebrado | Média | B16 |
| 4 | F3: BIOS mínima sem aviso | Média | B12 |
| 5 | S2a, S2b e valor enorme: textos e avisos | Baixa | B15 |
| 6 | S1: link inválido sem aviso | Baixa | B14 |
| 7 | M1: busca cortada sem aviso | Baixa | B1 |
| 8 | M2: contrato não explica a falta de preço | Baixa | B17 |
| 9 | F4: slots de memória da Machinist PR9 | Baixa | B13 |
