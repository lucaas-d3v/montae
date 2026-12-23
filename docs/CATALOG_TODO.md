# Catálogo — pendências de dados

Estado em 2026-12-22, depois da rodada de peças de entrada (`feat/pc-barato`) sobre a curadoria de 2026-12-20 e da saída
das ofertas da Amazon. Nada aqui
foi inventado: o que não pôde ser conferido ficou fora do catálogo ativo.

## Como os dados atuais foram obtidos

- **Preços:** página de cada produto, observada em 2026-12-20 (lote original) e 2026-12-22 (peças e ofertas mais baratas
  para montagens abaixo de R$ 3.000). No KaBuM!, o preço regular, o preço PIX, o vendedor, a disponibilidade e a campanha
  promocional vêm dos dados da própria página; na Terabyte, o total no cartão, o valor no PIX, o vendedor e as unidades que
  a página mostra. O horário exato está em `observed_at`. Oferta da Amazon não entra sem a API oficial dela
  (`docs/AFFILIATES.md`).
- **Especificações:** ficha oficial da AMD (CPUs Ryzen e consumo das Radeon), da NVIDIA (consumo das GeForce), da
  ASUS (PRIME B550M-A), da Kingston (KVR32N22S8/8), da ADATA (SU650), da Western Digital / SanDisk (WD Green) e da Intel
  ARK (Xeon). O que veio só da ficha do anúncio está dito em `notes`.

## Pendências, por prioridade

1. **Renovar os preços antes de 2026-12-27.** Depois de 7 dias eles passam a `aging` e cada montagem mostra
   "Preço visto em 20/12, confira na loja". Depois de 30 dias (a partir de 2027-01-19) ficam `stale` e o motor para de recomendar.
   Sete preços são de campanhas que terminam em 28/12/2026 ou 31/12/2026, e um de campanha até 31/12/2027 (a nota de
   cada registro diz qual).
2. **8 preços indisponíveis na observação** (`in_stock: false`):
   `ram-sgmax-sgm8gl2666l21d`, `ram-kingston-kvr32n22s8-8`, `ssd-sgmax-sgm480st`, `psu-msi-mag-a600dn`,
   `psu-gigabyte-p650g-pg5`, `ssd-prodrive-prosata301-240g`, `case-zalman-zm-t2-plus` e `gpu-rx550-4gb`.
3. **Radeon RX 6600:** não havia anúncio em estoque no KaBuM! em 2026-12-20 (só RX 580 e RX 7600). A ficha oficial já
   foi conferida: TBP de 132 W, fonte mínima de 450 W, conector de 8 pinos.
4. **Ryzen 5 5600:** não havia oferta do próprio KaBuM!, só de marketplace. A ficha oficial já foi conferida:
   AM4, 6 núcleos, 65 W, DDR4 e sem gráficos integrados. Entrou o Ryzen 5 5500, vendido pelo KaBuM!.
5. **Fichas da MSI:** `mb-msi-a520m-a-pro` e `mb-msi-pro-b650m-b` usam a ficha do anúncio. A lista de processadores e a
   BIOS mínima (`cpu_support`) foram lidas em msi.com em 2026-12-22. O chipset da PRO B650M-B continua ausente da ficha.
6. **AM5 e DDR5 ainda são escassos:** há uma placa AM5 e um módulo DDR5 (16 GB, R$ 2.659,99 na observação). Mais
   opções aumentam as recomendações com Ryzen 7600 e 8500G.
7. **Intel LGA1700:** só o Core i3-12100 e duas placas H610 com DDR4. As placas declaram a geração, não o modelo nem a
   BIOS mínima. LGA1851 não tem peça.
8. **Peças descartadas por falta de dado:** o cooler Husky Alisius 200 (a ficha diz "Todas as CPUs (exceto LGA2011)",
   sem lista de sockets) e o gabinete Fortrek GO12 (a ficha não informa os formatos de placa aceitos).
9. **Peças que perderam oferta mais barata com a saída da Amazon:** o Ryzen 3 3200G estava esgotado na Terabyte e na
   Pichau em 2026-12-22, e o PC mais barato do modo Seguro subiu de R$ 1.820,00 para R$ 1.875,58 no cartão (no PIX, de
   R$ 1.620,52 para R$ 1.652,94). O WD Green 480 GB só apareceu a R$ 759,80. Vale procurar de novo.
10. **Cooler da caixa com altura de terceiros:** a AMD não publica a altura do Wraith Stealth. O valor de 54 mm vem da
    medição do LanOC; outras medições vão de 51 a 60 mm, e o menor limite dos gabinetes ativos é 140 mm.
11. **Peças vistas e descartadas em 2026-12-23**, para não procurar de novo sem motivo:
    - Fonte Pure Power Core 500 W (PP-PS-CRN500FN, R$ 109,99 no PIX na Terabyte): sem selo 80 Plus, sem corrente em 12 V na
      ficha, com chave manual de 110/220 V e sem cabo de força.
    - Ryzen 3 3200G OEM (R$ 347,62 no PIX, parceiro da KaBuM!): vem sem cooler e mudou 4 de 192 buscas, com R$ 45 a menos.
    - Memória Macrovip 8 GB (R$ 388,89 no PIX): o anúncio é de uma versão "Intel".
    - RTX 3050 de 8 GB: quase o preço da RX 7600, que é mais forte. Intel Arc: todas esgotadas na Terabyte.
12. **PCYes B450:** o fabricante declara as séries Ryzen 1000 a 5000. O Ryzen 3 3200G é citado pelo nome só em outro
    anúncio da mesma placa. Se surgir uma lista por modelo, trocar a fonte.

## Arquivo

`data/catalog-archive.json` guarda 135 componentes (104 CPUs, 10 placas-mãe, 6 SSDs, 6 memórias, 3 fontes, 3 gabinetes,
2 GPUs e 1 cooler) e 1 preço histórico, o de `case-husky-dome-100` (observado em 2026-11-01). Seis peças foram para lá em
2026-12-22 porque só tinham oferta da Amazon: dois Xeon E5 (2620 v3 e 2637 v4), três placas X99 e uma memória ECC de
16 GB. O motor nunca recomendava nenhuma delas. No mesmo dia foram mais duas placas X99 que, além de
não ter lista de processadores (B19), tinham outro impedimento: a `mb-machinist-mr9a-pro`, esgotada a R$ 897,00 e sem o
tamanho da placa, e a `mb-aitek-delta-x99`, com ficha contraditória e sem página de fabricante para tirar a dúvida. As
outras placas X99 ficaram: basta a lista de processadores, ou a página do fabricante no caso da Machinist PR9. Para
reativar uma peça, mova o componente para `data/catalog.json` com um preço verificado e rode `make test`: o teste de
curadoria rejeita componente ativo sem preço e CPU ou placa-mãe com plataforma `unknown`.

## Lista de processadores da placa-mãe

Toda placa-mãe nova precisa de `cpu_support` para entrar em recomendação: um item por processador do catálogo com o mesmo
soquete, com `status`, `min_bios` quando a fonte exige, `bios_unlisted: true` quando ela aceita o processador e não diz a partir de qual BIOS, `source` (`manufacturer` ou `store`), `source_url` e `checked_at`.
Toda placa de vídeo deve ter `length_mm`, da própria placa e não da caixa; sem ele, a montagem sai com aviso.
Sem o item de `cpu_support`, o par fica "não confirmado". Todo cooler precisa de `height_mm`, e todo gabinete, de `max_cooler_height_mm`.

## Cooler que vem na caixa

Um processador só recebe `included_cooler` quando a página do produto lista o cooler no conteúdo da embalagem. A ficha do
fabricante não basta: a KaBuM! vende o Ryzen 5 5500 sem cooler, e a AMD o lista com o Wraith Stealth.
