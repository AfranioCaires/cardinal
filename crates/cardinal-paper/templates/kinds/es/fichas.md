---
title: Fichas
description: Una ficha por ítem, siempre con los mismos campos
aesthetic: especime
category: architecture
kind: Catálogo
name: Catálogo de servicios
code: CAT-SRV
version: 0.1
---

Una ficha por servicio de Facturación ERP, siempre con los mismos campos y una observación.

# Índice

| N.º | Servicio | Responsable | Criticidad |
|---|---|---|---|
| 01 | API de Facturación | Thiago Nogueira Bastos | Alta |
| 02 | Emisor NF-e | Thiago Nogueira Bastos | Alta |
| 03 | Cola de emisión | Felipe Sant’Anna | Alta |
| 04 | Base faturamento | Marcos Vinícius Pereira | Alta |
| 05 | Integrador Protheus | Marcos Vinícius Pereira | Media |
| 06 | Portal Fiscal | Ana Beatriz Coutinho | Media |

# Emisión

## 01 API de Facturación

| Campo | Valor |
|---|---|
| Identificador | api-faturamento |
| Stack | Rust, axum |
| Dirección | fat.santahelena.local/api |
| SLO | 99,9%, p95 de 300 ms |
| Depende de | banco-faturamento, fila-emissao |
| Runbook | RB-FAT-001 |

Lee Protheus por la réplica; nunca escribe en la base del ERP.

## 02 Emisor NF-e

| Campo | Valor |
|---|---|
| Identificador | emissor-nfe |
| Stack | Rust, tokio |
| Dirección | nfe.emitir (consume) |
| SLO | p95 hasta el protocolo de 10 s |
| Depende de | fila-emissao, SEFAZ-SP, bóveda de claves |
| Runbook | RB-FAT-006 |

Rechaza el mensaje sin clave idempotente; no intenta adivinar.

## 03 Cola de emisión

| Campo | Valor |
|---|---|
| Identificador | fila-emissao |
| Stack | RabbitMQ 3.13 |
| Dirección | amqp://mq01.cps:5672 |
| SLO | 0 mensajes perdidos |
| Depende de | — |
| Runbook | RB-PLT-004 |

Mensajes muertos en nfe.emitir.dlq; alerta por encima de cero.

# Datos

## 04 Base faturamento

| Campo | Valor |
|---|---|
| Identificador | banco-faturamento |
| Stack | PostgreSQL 16 |
| Dirección | pg-fat-01.cps:5432 |
| SLO | RPO de 5 min, RTO de 1 h |
| Depende de | — |
| Runbook | RB-DAD-002 |

evento_sefaz particionada por mes a partir de enero de 2027.

## 05 Integrador Protheus

| Campo | Valor |
|---|---|
| Identificador | integrador-protheus |
| Stack | Rust, cron |
| Dirección | pg-protheus-rep.cps:5432 |
| SLO | Retraso menor de 10 min |
| Depende de | Protheus 12 (réplica) |
| Runbook | RB-FAT-003 |

Límite de 40 conexiones en la réplica durante el cierre.

# Portales

## 06 Portal Fiscal

| Campo | Valor |
|---|---|
| Identificador | portal-fiscal |
| Stack | React 18, Vite |
| Dirección | fiscal.santahelena.local |
| SLO | 99,5% en horario comercial |
| Depende de | api-faturamento, autenticador |
| Runbook | RB-FAT-010 |

Si está caído no se detiene la emisión, solo la consulta y la reemisión.
