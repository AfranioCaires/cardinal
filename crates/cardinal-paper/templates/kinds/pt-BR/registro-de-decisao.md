---
title: Registro de decisão (ADR)
description: Contexto, decisão, alternativas
aesthetic: especime
category: decisions
kind: Registro de decisão
name: Particionar eventos da SEFAZ por mês
code: ADR-011
version: 0.1
---

| Número | Status | Data | Decidido por |
|---|---|---|---|
| ADR-011 | Proposta | 02.12.2026 | Comitê de arquitetura |

# Contexto

A tabela evento_sefaz tem **2,1 milhões** de linhas e cresce 71 mil por mês. A consulta do portal por nota leva **380 ms** no p95 e o VACUUM da tabela passou de 40 minutos.

A retenção fiscal exige guardar 5 anos, mas o portal só consulta os últimos 90 dias. A filial Recife **dobra o volume** em fevereiro de 2027.

# Decisão

> Particionar evento_sefaz por intervalo de recebido_em, uma partição por mês, criada 3 meses antes pelo pg_partman.

# Alternativas consideradas

| Alternativa | A favor | Contra | Veredito |
|---|---|---|---|
| Partição mensal | Poda por data; VACUUM por partição; arquivar é DETACH. | A chave primária passa a incluir recebido_em. | **Escolhida** |
| Índice BRIN | Uma linha de SQL; nada muda na aplicação. | Não resolve o VACUUM nem o arquivamento. | Recusada |
| Mover para o data lake | O banco fica pequeno. | O portal perde o histórico; a auditoria fiscal consulta o banco. | Recusada |

# Consequências

**Ganho.** A consulta de 90 dias cai para cerca de 40 ms; partições com mais de 5 anos saem com DETACH e vão para o arquivo frio.

**Custo.** A migração exige uma janela de 2 horas (MIG-2026-04) e toda chave estrangeira para evento_sefaz deixa de existir.

# Revisão

| Revisor | Área | Voto |
|---|---|---|
| Renata Albuquerque | Arquitetura | Aprovado |
| Thiago Nogueira Bastos | Plataforma | Aprovado |
| Cláudia Regina Monteiro | Financeiro | Aprovado |
| Felipe Sant’Anna | Segurança | Pendente |

Revisar em **junho de 2027**, ou antes se uma partição passar de 5 milhões de linhas.

---

Relacionadas: ADR-007 (fila de emissão idempotente) e ADR-009 (conciliação em lote noturno).
