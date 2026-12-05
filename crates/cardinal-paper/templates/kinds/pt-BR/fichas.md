---
title: Fichas
description: Uma ficha por item, sempre com os mesmos campos
aesthetic: especime
category: architecture
kind: Catálogo
name: Catálogo de serviços
code: CAT-SRV
version: 0.1
---

Uma ficha por serviço do Faturamento ERP, sempre com os mesmos campos e uma observação.

# Índice

| Nº | Serviço | Dono | Criticidade |
|---|---|---|---|
| 01 | API de Faturamento | Thiago Nogueira Bastos | Alta |
| 02 | Emissor NF-e | Thiago Nogueira Bastos | Alta |
| 03 | Fila de emissão | Felipe Sant’Anna | Alta |
| 04 | Banco faturamento | Marcos Vinícius Pereira | Alta |
| 05 | Integrador Protheus | Marcos Vinícius Pereira | Média |
| 06 | Portal Fiscal | Ana Beatriz Coutinho | Média |

# Emissão

## 01 API de Faturamento

| Campo | Valor |
|---|---|
| Identificador | api-faturamento |
| Stack | Rust, axum |
| Endereço | fat.santahelena.local/api |
| SLO | 99,9%, p95 de 300 ms |
| Depende de | banco-faturamento, fila-emissao |
| Runbook | RB-FAT-001 |

Lê o Protheus pela réplica; nunca escreve na base do ERP.

## 02 Emissor NF-e

| Campo | Valor |
|---|---|
| Identificador | emissor-nfe |
| Stack | Rust, tokio |
| Endereço | nfe.emitir (consome) |
| SLO | p95 até o protocolo de 10 s |
| Depende de | fila-emissao, SEFAZ-SP, cofre de chaves |
| Runbook | RB-FAT-006 |

Rejeita mensagem sem chave idempotente; não tenta adivinhar.

## 03 Fila de emissão

| Campo | Valor |
|---|---|
| Identificador | fila-emissao |
| Stack | RabbitMQ 3.13 |
| Endereço | amqp://mq01.cps:5672 |
| SLO | 0 mensagens perdidas |
| Depende de | — |
| Runbook | RB-PLT-004 |

Mensagens mortas em nfe.emitir.dlq; alerta acima de zero.

# Dados

## 04 Banco faturamento

| Campo | Valor |
|---|---|
| Identificador | banco-faturamento |
| Stack | PostgreSQL 16 |
| Endereço | pg-fat-01.cps:5432 |
| SLO | RPO de 5 min, RTO de 1 h |
| Depende de | — |
| Runbook | RB-DAD-002 |

evento_sefaz particionada por mês a partir de janeiro de 2027.

## 05 Integrador Protheus

| Campo | Valor |
|---|---|
| Identificador | integrador-protheus |
| Stack | Rust, cron |
| Endereço | pg-protheus-rep.cps:5432 |
| SLO | Atraso menor que 10 min |
| Depende de | Protheus 12 (réplica) |
| Runbook | RB-FAT-003 |

Limite de 40 conexões na réplica durante o fechamento.

# Portais

## 06 Portal Fiscal

| Campo | Valor |
|---|---|
| Identificador | portal-fiscal |
| Stack | React 18, Vite |
| Endereço | fiscal.santahelena.local |
| SLO | 99,5% em horário comercial |
| Depende de | api-faturamento, autenticador |
| Runbook | RB-FAT-010 |

Fora do ar não para a emissão, só a consulta e a reemissão.
