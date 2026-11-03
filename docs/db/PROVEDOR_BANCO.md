# Banco de dados: Neon × Supabase (RF-73)

**Data:** 02/11/2026 · **Situação:** recomendação **Supabase Free**, por critérios objetivos sobre os limites oficiais
conferidos nesta data e sobre o uso real que a API de M3 faz do banco. **A medição nos dois provedores continua
pendente:** não há conta nem credencial nesta máquina, e criar conta com dados pessoais é ação do proprietário (seção
5). Nada foi contratado, ativado ou publicado.

RF-73 manda hospedar o PostgreSQL em serviço externo gratuito e escolher entre Neon e Supabase "comparando limites
gratuitos, performance, conexões e integração com Render". C-10 limita toda a infraestrutura a R$ 50/mês antes da
receita.

## 1. Limites oficiais do plano gratuito (conferidos em 02/11/2026)

| Critério | Neon Free | Supabase Free |
| --- | --- | --- |
| Armazenamento | 1 GB por projeto (20 GB somando projetos) | 500 MB por banco |
| Computação | **100 CU-h/mês por projeto**, até 2 CU | CPU compartilhada, 0,5 GB de RAM (Nano); sem cota de horas publicada |
| Ao esgotar a computação | **Computação suspensa até o próximo ciclo** ou upgrade | Não se aplica |
| Inatividade | Suspende após 5 min sem uso; não desativável no gratuito; volta sozinha na próxima conexão | **Projeto pausa após 7 dias de pouca atividade**; volta só com **"Resume" manual no painel**; restaurável por até 1 ano |
| O que conta como atividade | — | Requisições ao banco; "algumas por dia" costumam bastar, sem garantia |
| Egress | 5 GB/mês por projeto | 5 GB + 5 GB em cache |
| Backup e restauração | Restauração instantânea de até 6 h (até 1 GB de histórico de mudanças) | **Sem backup e sem PITR** no gratuito |
| Conexões | 104 em 0,25 CU (97 livres); pooler PgBouncer em modo transação, até 10.000 clientes | Nano: 60 diretas; pooler compartilhado com até 200 clientes, pool padrão de 15 |
| Prepared statements no pooler | Sim, no nível do protocolo (PgBouncer 1.22+) | **Não no modo transação** (porta 6543); sim no modo sessão (5432) |
| IPv4 | Sim, direto e pelo pooler | Conexão direta **só IPv6** (IPv4 é add-on pago); pooler compartilhado em IPv4 |
| Projetos | 100 | 2 ativos |
| Suporte | Comunidade | Comunidade |
| Plano pago mais barato | Launch: US$ 0,106/CU-h e US$ 0,35/GB-mês, sem mínimo | Pro: a partir de US$ 25/mês |

**Render** não tem saída IPv6 ("Render doesn't support outbound IPv6", artigo do Render de 23/10/2026). Do Render, o
Supabase só é alcançável pelo pooler compartilhado.

Fontes: [Neon Plans](https://neon.com/docs/introduction/plans) (página atualizada em 23/10/2026),
[Neon connection pooling](https://neon.com/docs/connect/connection-pooling),
[Supabase pricing](https://supabase.com/pricing),
[Supabase compute and disk](https://supabase.com/docs/guides/platform/compute-and-disk),
[Supabase: conectar ao Postgres](https://supabase.com/docs/guides/database/connecting-to-postgres),
[Supabase: pausa de projetos](https://supabase.com/docs/guides/platform/free-project-pausing) e
[Render: conectar ao Supabase](https://render.com/articles/how-to-connect-a-render-service-to-supabase-postgres).

## 2. O que o Montaê faz com o banco (medido no código, não estimado)

| Quem | O que faz | Quando |
| --- | --- | --- |
| API (M3) | Carrega o catálogo publicado | Na subida e quando a revisão muda |
| API (M3) | Consulta a revisão (`SELECT revision FROM catalog_info`) | A cada 60 s, **só se houve tráfego** de catálogo, recomendação ou histórico desde a última vez |
| API (M3) | Lê o histórico de um componente | Na primeira visita ao gráfico depois de cada revisão; repetidas, saem da memória |
| API (M3) | Nada | `/health`, e qualquer período sem tráfego |
| Operador | `montae-db import-catalog` | A cada coleta manual (C-02), ao menos semanal |
| Worker (M4) | Observações e tentativas de coleta | A cada hora, quando existir |

A carga do catálogo transfere da ordem do arquivo versionado (144 KB hoje, 163 componentes e 37 ofertas).

## 3. Comparação pelo uso real

| Ponto | Neon | Supabase |
| --- | --- | --- |
| **Cota de computação** | **Risco principal.** Com tráfego o dia todo, a API consulta a revisão a cada 60 s e o banco não suspende: 0,25 CU × 730 h ≈ 182 CU-h/mês, contra 100. **O banco para por volta do dia 16** e só volta no ciclo seguinte. Espaçar a verificação para 30 min caberia na cota, mas atrasaria a publicação de cada mudança em até 30 min (RF-89) | Sem cota de horas |
| **Inatividade** | Volta sozinha; a primeira consulta paga o tempo de acordar [NC: medir] | Pausa após 7 dias com pouca atividade e **só volta com ação manual**, o que contraria a diretriz de autonomia. Mitigação: o worker de M4 (a cada hora) e o backup diário (seção 4) são atividade; enquanto não existirem, a coleta manual semanal fica no limite |
| Espaço | 1 GB | 500 MB: o banco local com o catálogo e o histórico de teste ocupa cerca de 9 MB; o histórico projetado é de cerca de 40 MB/ano com 5.000 ofertas (`ARCHITECTURE.md`, seção 4) |
| Egress (5 GB nos dois) | Recarga a cada revisão: com o worker de hora em hora, até 24 recargas/dia por instância acordada, cerca de 3,5 MB/dia hoje. Com 5.000 componentes (cerca de 6 MB por carga), chegaria a 4,3 GB/mês: antes disso, a API precisa ler só o que mudou | Igual |
| Conexões | API 2 + worker 1 + ferramentas 2 = 5, bem abaixo do limite | Idem, dentro do pool de 15 do modo sessão |
| Render | Conexão direta, IPv4 | **Pooler compartilhado, modo sessão (porta 5432)**; a direta é IPv6 |
| Backend Rust (sqlx 0.9, rustls) | Direta ou pooler | Modo sessão. O modo transação quebraria as consultas, e `montae_db::connect` o recusa com mensagem clara |
| Migrações e `pg_dump` | Conexão direta | Modo sessão do pooler (ou direta, de uma rede com IPv6) |
| Backup | 6 h de restauração instantânea; o backup diário próprio continua necessário (RF-21) | Nenhum: depende do backup diário próprio |
| Custo de sair do gratuito | Launch, por uso: 100 CU-h extras ≈ R$ 57/mês | Pro: ≈ R$ 135/mês, acima do teto |

Câmbio usado: US$ 1 ≈ R$ 5,20 mais IOF, premissa conservadora (último valor datado encontrado: R$ 5,15 em 16/09/2026).
**Nenhum plano pago cabe no teto ao lado do worker; o provedor escolhido precisa caber no gratuito com folga.**

## 4. Recomendação: Supabase Free

1. **A falha típica do Neon é a pior para o produto:** tráfego pago é exatamente o que esgota a cota, e o banco para
   até o mês seguinte. A API mantém o último catálogo em memória, mas uma instância que dorme e acorda (Render Free)
   não tem como carregá-lo, e o site fica sem catálogo.
2. **O risco do Supabase é contornável com o que o projeto já vai ter:** a pausa exige uma semana de pouca atividade,
   e o worker horário (M4) e o backup diário são atividade. Até lá, a coleta manual é ao menos semanal.
3. **Conexão:** pooler compartilhado em modo sessão, porta 5432, com `sslmode=require`:

   ```text
   postgres://postgres.<ref-do-projeto>:<senha>@aws-0-<região>.pooler.supabase.com:5432/postgres?sslmode=require
   ```

   Região: a mais próxima do Render (Virginia), `us-east-1`.

**Condições para confirmar a escolha (abertas):**

- medir os dois provedores com a sonda (seção 5) e conferir a latência a partir do Render;
- agendar o backup diário antes de a produção depender do banco (`docs/db/OPERACAO_BANCO.md`);
- se a medição mostrar latência ruim no pooler compartilhado, ou se a definição de "atividade" se mostrar mais
  exigente, reavaliar. O Neon segue como alternativa **se** a verificação da API for espaçada, com o atraso de
  publicação explicitado ao proprietário.

## 5. Como medir (pendente; ação do proprietário)

**O que falta:** uma conta gratuita em cada provedor, **sem cartão**, criada pelo proprietário, e a URL de conexão de
cada uma. Nada disso existe nesta máquina em 02/11/2026: não há `.env.providers` nem variável de provedor.

1. Criar um projeto em cada provedor, na região mais próxima do Render (Virginia, EUA).
2. Guardar as URLs fora do Git, em `.env.providers` na raiz (já ignorado), com `sslmode=require`. No Supabase, a do
   pooler em modo sessão, porta 5432.
3. Rodar a sonda, que **grava no banco apontado**: aplica as migrações, importa o catálogo e mede conexão, latência,
   migração, importação, exportação, carga do catálogo publicado e consulta da revisão:

   ```bash
   DATABASE_URL='<url do Neon>' make db-probe
   DATABASE_URL='<url do Supabase>' make db-probe
   ```

4. Para medir o banco acordando, rodar de novo depois de 10 minutos parado: o Neon terá suspendido.
5. Ensaiar backup e restauração em cada um (`docs/db/OPERACAO_BANCO.md`).
6. Colar os relatórios na seção 6 e confirmar ou trocar a escolha.

**Fora do alcance da sonda local:** latência a partir do Render e consumo em 72 h de coleta. Os dois exigem um
processo rodando no Render com `DATABASE_URL`, o que é publicação e depende de aprovação, e o worker de M4.

## 6. Resultados

**Banco local, não é medição de provedor.** Sonda de M3 no PostgreSQL 17.6 do `make db-up`, num banco novo, em
02/11/2026:

| Medida | Valor |
| --- | --- |
| Provedor (domínio) | endereço IP |
| Versão do PostgreSQL | 17.6 |
| max_connections | 100 |
| Primeira conexão | 112.3 ms |
| Latência de `SELECT 1` (20 amostras) | p50 0.4 ms · p95 0.5 ms · máx. 0.5 ms |
| Migrações (as duas, banco vazio) | 80.7 ms |
| Importação do catálogo | 101.7 ms |
| Exportação do catálogo | 24.3 ms |
| Carga do catálogo publicado (API) | 22.3 ms |
| Consulta da revisão (API, a cada 60 s) | 0.8 ms |
| Ida e volta | idêntica ao arquivo |
| Tamanho do banco | 9.0 MB |

**Neon:** pendente. **Supabase:** pendente.
