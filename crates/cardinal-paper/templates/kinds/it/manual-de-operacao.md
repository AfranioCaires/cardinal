---
title: Manuale operativo
description: Passaggi e comandi
aesthetic: especime
category: operations
kind: Manuale operativo
name: Rielaborare la coda di emissione
code: RB-FAT-006
version: 0.1
---

::toc

::pagebreak

# Quando usarlo

Cosa fare quando le note restano bloccate In emissione: diagnosticare, mettere in pausa, rielaborare e avvisare il Fiscale.

| Voce | Valore |
|---|---|
| Segnale | fila_nfe_idade sopra i 120 s per 5 min, oppure il Fiscale segnala una nota ferma. |
| Prerequisiti | Accesso al bastion, ruolo fat-operador su RabbitMQ, VPN della sede. |
| Responsabile | Platform Engineering, reperibilità 24 h. |
| Ultima prova | Game day del 14.11.2026. |

# Diagnosi

## Vedere la dimensione e l'età della coda

```sh
rabbitmqadmin list queues name messages consumers | grep nfe
```

## Vedere se l'Emittente sta rifiutando messaggi

```sh
kubectl -n faturamento logs deploy/emissor-nfe --since=15m | grep -c rejeitada
```

# Rielaborare le note bloccate

## Mettere in pausa il consumo

Solo se l'Emittente sta rifiutando messaggi.

```sh
kubectl -n faturamento scale deploy/emissor-nfe --replicas=0
```

## Rimettere in coda i messaggi rifiutati

```sh
fat-ops dlq replay --from nfe.emitir.dlq --to nfe.emitir --limit 2000
```

## Riprendere il consumo

Seguire finché la coda non si svuota.

```sh
kubectl -n faturamento scale deploy/emissor-nfe --replicas=3
fat-ops fila watch nfe.emitir --ate-vazia
```

# Allarmi

| Allarme | Soglia | Cosa indica |
|---|---|---|
| fila_nfe_idade | 120 s | Messaggi fermi nella coda. |
| fila_nfe_dlq | 1 msg | L'Emittente ha rifiutato qualche messaggio. |
| emissor_rejeicao_taxa | 2% | La SEFAZ sta rifiutando note. |
| sefaz_latencia_p95 | 20 s | La SEFAZ è lenta. |
| certificado_a1_expira | 30 giorni | Il certificato di una filiale sta per scadere. |

# Contatti

| Contatto | Quando chiamare |
|---|---|
| Reperibile Piattaforma | Sempre. |
| Luíza Fernandes de Carvalho, Fiscale | Più di 100 note bloccate. |
| Supporto SEFAZ-SP | Rifiuto in massa senza modifiche da parte nostra. |

# Dopo

- Registrare nel canale #fat-incidentes quanti messaggi sono tornati e quanti sono stati rifiutati di nuovo.
- Più di 100 note bloccate per oltre 30 minuti diventano un incidente **SEV-2**, con rapporto.
