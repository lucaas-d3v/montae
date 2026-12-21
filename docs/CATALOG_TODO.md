# Catálogo — pendências de dados

Estado em 2026-12-20, depois da curadoria da Fase 3 da missão de lançamento. Nada aqui foi inventado: o que não pôde
ser conferido ficou fora do catálogo ativo.

## Como os dados atuais foram obtidos

- **Preços:** página de cada produto, observada entre 15:37 e 15:47 UTC de 2026-12-20. No KaBuM!, o preço regular,
  o preço PIX, o vendedor, a disponibilidade e a campanha promocional vêm dos dados da própria página; na Amazon
  Brasil, o preço do buybox e o texto de disponibilidade. O horário exato está em `observed_at`.
- **Especificações:** ficha oficial da AMD (CPUs Ryzen e consumo das Radeon), da NVIDIA (consumo das GeForce), da
  ASUS (PRIME B550M-A) e da Intel ARK (Xeon). O que veio só da ficha do anúncio está dito em `notes`.

## Pendências, por prioridade

1. **Renovar os preços antes de 2026-12-27.** Depois de 7 dias eles passam a `aging` e cada montagem mostra
   "Preço visto em 20/12, confira na loja". Depois de 30 dias (a partir de 2027-01-19) ficam `stale` e o motor para de recomendar.
   Sete preços são de campanhas que terminam em 28/12/2026 ou 31/12/2026, e um de campanha até 31/12/2027 (a nota de
   cada registro diz qual).
2. **9 preços indisponíveis na observação** (`in_stock: false`): `mb-machinist-mr9a-pro`,
   `ram-sgmax-sgm8gl2666l21d`, `ram-kingston-kvr32n22s8-8`, `ssd-sgmax-sgm480st`, `psu-msi-mag-a600dn`,
   `psu-gigabyte-p650g-pg5`, `ssd-prodrive-prosata301-240g`, `case-zalman-zm-t2-plus` e `gpu-rx550-4gb`.
3. **Radeon RX 6600:** não havia anúncio em estoque no KaBuM! em 2026-12-20 (só RX 580 e RX 7600). A ficha oficial já
   foi conferida: TBP de 132 W, fonte mínima de 450 W, conector de 8 pinos.
4. **Ryzen 5 5600:** não havia oferta do próprio KaBuM!, só de marketplace. A ficha oficial já foi conferida:
   AM4, 6 núcleos, 65 W, DDR4 e sem gráficos integrados. Entrou o Ryzen 5 5500, vendido pelo KaBuM!.
5. **Fichas da MSI:** `mb-msi-a520m-a-pro` e `mb-msi-pro-b650m-b` usam a ficha do anúncio, porque msi.com respondeu
   HTTP 403 ao acesso automático. A ficha da PRO B650M-B não informa o chipset, e ele ficou ausente.
6. **AM5 e DDR5 ainda são escassos:** há uma placa AM5 e um módulo DDR5 (16 GB, R$ 2.659,99 na observação). Mais
   opções aumentam as recomendações com Ryzen 7600 e 8500G.
7. **Intel LGA1700/LGA1851:** nenhuma peça no catálogo ativo.
8. **Peças descartadas por falta de dado:** o cooler Husky Alisius 200 (a ficha diz "Todas as CPUs (exceto LGA2011)",
   sem lista de sockets) e o gabinete Fortrek GO12 (a ficha não informa os formatos de placa aceitos).
9. **`psu-msi-mag-a650bn`:** em 2026-12-20 a Amazon não exibia oferta em destaque. O componente e o preço de
   2026-10-25 foram para o arquivo.
10. **Cooler incluso na caixa:** o Wraith Stealth do Ryzen 5 5500/7600 não é modelado, e o motor sempre soma um cooler
    à montagem. Mudar isso exige um campo novo no catálogo e regra no motor.

## Arquivo

`data/catalog-archive.json` guarda 129 componentes (103 CPUs, 6 SSDs, 5 placas-mãe, 5 memórias, 3 GPUs, 3 fontes,
3 gabinetes e 1 cooler) e 3 preços históricos: a MSI A650BN (2026-10-25) e os dois itens exclusivos da `main`
(`case-husky-dome-100` e `gpu-pcyes-rx550-4gb-edge`, observados em 2026-11-01). Para reativar uma peça, mova o componente para
`data/catalog.json` com um preço verificado e rode `make test`: o teste de curadoria rejeita componente ativo sem
preço e CPU ou placa-mãe com plataforma `unknown`.
