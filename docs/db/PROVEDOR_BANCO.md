# Banco de dados: Neon × Supabase (RF-73)

**Data:** 02/11/2026 · **Situação:** escolha **provisória**, pela leitura dos limites oficiais. **A medição real está pendente:** só o proprietário pode criar as contas, e em 02/11/2026 ele optou por deixá-la para depois. A escolha final depende dela.

RF-73 manda hospedar o PostgreSQL em serviço externo gratuito e escolher entre Neon e Supabase na implementação, "comparando limites gratuitos, performance, conexões e integração com Render". C-10 limita toda a infraestrutura a R$ 50/mês antes da receita.

## 1. Limites oficiais (consultados em 02/11/2026)

| Critério | Neon Free | Supabase Free |
| --- | --- | --- |
| Armazenamento | 1 GB por projeto | 500 MB por banco |
| Computação | **100 CU-h/mês por projeto**; até 2 CU | CPU compartilhada, 500 MB de RAM; nenhuma cota de horas publicada |
| Ao esgotar | **Computação suspensa até o próximo ciclo**; dados preservados | Não se aplica |
| Suspensão por inatividade | Após 5 min sem uso; não pode ser desligada | **Projeto pausa após 1 semana sem atividade**; a página não define "atividade" |
| Volta da suspensão | Automática, na próxima conexão | Pausa exige reativar no painel [NC] |
| Egress | 5 GB/mês | 5 GB + 5 GB em cache |
| Restauração | Histórico de 6 h | Sem backup e sem PITR no gratuito |
| Projetos | 100 | 2 ativos |
| Conexões | 104 por compute de 0,25 CU (97 livres); pooler PgBouncer com até 10.000 clientes | Não publicado para o plano gratuito |
| IPv4 | Sim | Conexão direta **só IPv6**; pooler compartilhado em IPv4 (sessão na porta 5432, transação na 6543) |
| Plano pago mais barato | Launch: por uso, US$ 0,106/CU-h e US$ 0,35/GB-mês, sem mínimo | Pro: a partir de US$ 25/mês |

Fontes: [Neon Plans](https://neon.com/docs/introduction/plans) (atualizada em 23/10/2026), [Neon connection pooling](https://neon.com/docs/connect/connection-pooling), [Supabase pricing](https://supabase.com/pricing), [Supabase: conectar ao Postgres](https://supabase.com/docs/guides/database/connecting-to-postgres). **[NC]** = não confirmado na documentação lida.

## 2. Encaixe no Montaê

**Carga prevista.** M3: a API carrega o catálogo do banco ao acordar e confere mudanças a cada 60 s enquanto houver tráfego. M4: o worker roda a cada hora. M6: o histórico cresce cerca de 40 MB por ano (`ARCHITECTURE.md`, seção 4).

| Ponto | Neon | Supabase |
| --- | --- | --- |
| Cota de computação | **Risco principal.** Worker de hora em hora mais 5 min até suspender: cerca de 30 CU-h/mês com execuções de 5 min. Sobram cerca de 70 CU-h, perto de 9 h/dia de API acordada. Com marketing pago e tráfego o dia todo, o consumo chega a 182 CU-h/mês e **o banco para até o mês seguinte** | Sem cota de horas no gratuito |
| Tempo de resposta | Primeira consulta depois de suspenso paga o tempo de acordar | Sempre ligado, enquanto houver atividade semanal |
| Pausa | Não pausa | O worker de hora em hora mantém atividade; sem worker (até M4), **o banco pode pausar** |
| Espaço | 1 GB | 500 MB: o histórico cabe por anos; acompanhar outras tabelas |
| Backup | 6 h de histórico | Nenhum: depende do `tools/db/backup.sh` diário fora do provedor |
| Render (sem IPv6 de saída [NC]) | Conexão direta funciona | Usar o pooler compartilhado, modo sessão |
| Migrações e `pg_dump` | Conexão direta | Pooler em modo sessão |

**C-10.** Os dois planos gratuitos custam R$ 0. Já os planos pagos não cabem no teto ao lado do worker: Supabase Pro custa cerca de R$ 135/mês. No Neon Launch, 100 CU-h extras custam cerca de R$ 57/mês. Os valores usam US$ 1 ≈ R$ 5,20 mais IOF, premissa conservadora; o último câmbio datado encontrado foi R$ 5,15, em 16/09/2026. **Por isso, o provedor escolhido precisa caber no plano gratuito com folga.**

## 3. Recomendação provisória: Supabase Free

1. **A falha do Neon é a pior para a diretriz de autonomia:** esgotar a cota suspende o banco até o mês seguinte, e tráfego pago é exatamente o que a esgota. Com a regra de 6 horas (RF-02), em menos de um dia o site fica sem recomendações.
2. O Supabase não tem cota de horas no gratuito, e a coleta de hora em hora mantém o projeto ativo.
3. Os riscos do Supabase são contornáveis:
   - 500 MB cabem por anos;
   - a falta de backup já exige o backup diário próprio, como no Neon (6 h não bastam para RF-21);
   - IPv6 se resolve com o pooler em modo sessão.

**Riscos que ficam abertos:**

- **Pausa antes de M4.** Enquanto não houver worker (M3 sem M4), nada garante atividade semanal. O banco só entra em produção na virada de M3, então o risco vale a partir daí.
- **Definição de "atividade" e reativação de projeto pausado**, não confirmadas na documentação.
- **Egress de 5 GB nos dois.** Recarregar o catálogo inteiro a cada vez que o Render acorda pode chegar perto do limite com um catálogo grande. M3 precisa ler só o que mudou (`catalog_changes`).

## 4. Como medir (pendente; ação do proprietário)

1. Criar um projeto gratuito em cada provedor, **sem cadastrar cartão**, na região mais próxima do Render (Virginia, EUA).
2. Para cada um, guardar a URL de conexão **direta** (no Supabase, a do pooler em modo sessão, porta 5432) num arquivo fora do Git, por exemplo `.env.providers` na raiz, já ignorado.
3. Rodar a sonda, que **aplica as migrações e importa o catálogo** no banco apontado:

   ```bash
   DATABASE_URL='<url do Neon>' make db-probe
   DATABASE_URL='<url do Supabase>' make db-probe
   ```

4. Para medir o banco acordando, rodar de novo depois de 10 minutos parado: o Neon terá suspendido.
5. Ensaiar o backup contra cada um: `DATABASE_URL=... tools/db/backup.sh neon.dump`. Restaurar num banco vazio, com `TARGET_DATABASE_URL=... tools/db/restore.sh neon.dump`.
6. Colar os relatórios na seção 5 e confirmar ou trocar a escolha.

**Ainda fora do alcance da sonda:** conexão a partir do Render e consumo da cota em 72 h de coleta simulada. Os dois dependem de M3 e M4, quando haverá processo rodando no Render e worker.

## 5. Resultados

**Exemplo, não é medição de provedor.** Relatório da sonda no PostgreSQL 17.6 local do `make db-up`, em 02/11/2026:

| Medida | Valor |
| --- | --- |
| Provedor (domínio) | endereço IP |
| Versão do PostgreSQL | 17.6 |
| max_connections | 100 |
| Primeira conexão | 103.5 ms |
| Latência de `SELECT 1` (20 amostras) | p50 0.4 ms · p95 0.5 ms · máx. 0.5 ms |
| Migrações | 5.3 ms |
| Importação do catálogo | 127.5 ms |
| Exportação do catálogo | 22.1 ms |
| Ida e volta | idêntica ao arquivo |
| Tamanho do banco | 9.0 MB |

**Neon:** pendente. **Supabase:** pendente.
