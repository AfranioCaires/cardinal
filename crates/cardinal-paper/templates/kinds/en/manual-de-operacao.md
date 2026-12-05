---
title: Runbook
description: Steps and commands
aesthetic: especime
category: operations
kind: Runbook
name: Reprocess the issuing queue
code: RB-FAT-006
version: 0.1
---

::toc

::pagebreak

# When to use

What to do when invoices get stuck in Issuing: diagnose, pause, reprocess and notify Tax.

| Item | Value |
|---|---|
| Signal | fila_nfe_idade above 120 s for 5 min, or Tax reports a stalled invoice. |
| Prerequisites | Bastion access, fat-operador role in RabbitMQ, headquarters VPN. |
| Owner | Platform Engineering, 24 h on call. |
| Last rehearsal | Game day of 14.11.2026. |

# Diagnosis

## Check the queue size and age

```sh
rabbitmqadmin list queues name messages consumers | grep nfe
```

## Check whether the Issuer is rejecting messages

```sh
kubectl -n faturamento logs deploy/emissor-nfe --since=15m | grep -c rejeitada
```

# Reprocess stuck invoices

## Pause consumption

Only if the Issuer is rejecting messages.

```sh
kubectl -n faturamento scale deploy/emissor-nfe --replicas=0
```

## Return the rejected messages to the queue

```sh
fat-ops dlq replay --from nfe.emitir.dlq --to nfe.emitir --limit 2000
```

## Resume consumption

Watch until the queue empties.

```sh
kubectl -n faturamento scale deploy/emissor-nfe --replicas=3
fat-ops fila watch nfe.emitir --ate-vazia
```

# Alerts

| Alert | Threshold | What it indicates |
|---|---|---|
| fila_nfe_idade | 120 s | Messages stalled in the queue. |
| fila_nfe_dlq | 1 msg | The Issuer rejected a message. |
| emissor_rejeicao_taxa | 2% | SEFAZ is rejecting invoices. |
| sefaz_latencia_p95 | 20 s | SEFAZ is slow. |
| certificado_a1_expira | 30 days | A branch's certificate is about to expire. |

# Contacts

| Contact | When to call |
|---|---|
| Platform on-call | Always. |
| Luíza Fernandes de Carvalho, Tax | More than 100 stuck invoices. |
| SEFAZ-SP support | Mass rejection with no change on our side. |

# Afterwards

- Record in the #fat-incidentes channel how many messages came back and how many were rejected again.
- More than 100 invoices stuck for over 30 minutes become a **SEV-2** incident, with a report.
