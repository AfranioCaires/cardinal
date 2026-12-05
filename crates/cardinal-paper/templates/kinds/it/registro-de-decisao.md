---
title: Registro delle decisioni (ADR)
description: Contesto, decisione, alternative
aesthetic: especime
category: decisions
kind: Registro delle decisioni
name: Partizionare gli eventi della SEFAZ per mese
code: ADR-011
version: 0.1
---

| Numero | Stato | Data | Deciso da |
|---|---|---|---|
| ADR-011 | Proposta | 02.12.2026 | Comitato di architettura |

# Contesto

La tabella evento_sefaz ha **2,1 milioni** di righe e cresce di 71 mila al mese. La query del portale per nota impiega **380 ms** al p95 e il VACUUM della tabella ha superato i 40 minuti.

La conservazione fiscale richiede 5 anni, ma il portale consulta solo gli ultimi 90 giorni. La filiale di Recife **raddoppia il volume** a febbraio 2027.

# Decisione

> Partizionare evento_sefaz per intervallo di recebido_em, una partizione al mese, creata 3 mesi prima da pg_partman.

# Alternative considerate

| Alternativa | A favore | Contro | Verdetto |
|---|---|---|---|
| Partizione mensile | Pruning per data; VACUUM per partizione; archiviare è un DETACH. | La chiave primaria passa a includere recebido_em. | **Scelta** |
| Indice BRIN | Una riga di SQL; nell'applicazione non cambia nulla. | Non risolve né il VACUUM né l'archiviazione. | Scartata |
| Spostare nel data lake | Il database resta piccolo. | Il portale perde lo storico; l'audit fiscale interroga il database. | Scartata |

# Conseguenze

**Vantaggio.** La query sui 90 giorni scende a circa 40 ms; le partizioni con più di 5 anni escono con DETACH e vanno nell'archivio freddo.

**Costo.** La migrazione richiede una finestra di 2 ore (MIG-2026-04) e ogni chiave esterna verso evento_sefaz cessa di esistere.

# Revisione

| Revisore | Area | Voto |
|---|---|---|
| Renata Albuquerque | Architettura | Approvato |
| Thiago Nogueira Bastos | Piattaforma | Approvato |
| Cláudia Regina Monteiro | Finanza | Approvato |
| Felipe Sant’Anna | Sicurezza | In sospeso |

Rivedere a **giugno 2027**, o prima se una partizione supera i 5 milioni di righe.

---

Correlate: ADR-007 (coda di emissione idempotente) e ADR-009 (riconciliazione batch notturna).
