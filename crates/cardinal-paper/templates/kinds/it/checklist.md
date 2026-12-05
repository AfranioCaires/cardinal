---
title: Checklist
description: Campi, voci con evidenza e firme
aesthetic: especime
category: operations
kind: Checklist
name: Checklist di go-live della Fatturazione
code: CHK-FAT-GL
version: 0.1
---

| Campo | Valore |
|---|---|
| Filiale | Campinas (CPS1) |
| Finestra | 13.01.2027, dalle 22:00 alle 02:00 |
| Versione | 4.19.0 |
| Coordinatore | Thiago Nogueira Bastos |
| Reperibile fiscale | Luíza Fernandes de Carvalho |
| Modifica | GMUD-2027-0042 |

# Prima della finestra

| N. | Voce | Chi | Quando | Evidenza |
|---|---|---|---|---|
| 1.1 | Prova completa in collaudo con la base del 30.12.2026. | MVP | 08.01 16:20 | 3 h 12 min |
| 1.2 | Certificato A1 di CPS1 installato nell'Emittente e valido. | TNB | 09.01 10:05 | Scade il 22.09.2027 |
| 1.3 | Comunicazione ai venditori interni e alla spedizione. | DKS | 09.01 11:40 | E-mail del 09.01 |
| 1.4 | Protheus in sola lettura dalle 21:30. | | | |
| 1.5 | Backup completo del database e test di ripristino. | | | |

# Apertura della finestra

| N. | Voce | Chi | Quando | Evidenza |
|---|---|---|---|---|
| 2.1 | Coda nfe.emitir vuota e vecchio Emittente fermo. | | | |
| 2.2 | Migrazione applicata; conteggio delle note uguale nelle due basi. | | | |
| 2.3 | Certificato letto dal vault dal nuovo Emittente. | | | |
| 2.4 | Prima nota di prova autorizzata e annullata. | | | |

# Validazione

| N. | Misurare | Valore letto | Atteso |
|---|---|---|---|
| 3.1 | Note autorizzate nella prima ora. | | ≥ 300 |
| 3.2 | p95 dall'ordine chiuso alla nota autorizzata. | | ≤ 10 s |
| 3.3 | Messaggi in nfe.emitir.dlq. | | 0 |
| 3.4 | Rifiuti per duplicazione sulla SEFAZ-SP. | | 0 |

# Criteri di rollback

Se **una qualsiasi** delle condizioni seguenti si verifica entro le 01:30, il coordinatore esegue il rollback e Protheus torna a emettere.

- Più di 20 note In emissione per più di 5 minuti.
- Qualsiasi rifiuto per duplicazione o numero ripetuto.
- Portale Fiscale fuori servizio per più di 10 minuti.
- Protheus ha ricevuto un nuovo ordine dopo le 21:30.

# Firme

| Nome | Ruolo | Data e ora | Go / No-go |
|---|---|---|---|
| Thiago Nogueira Bastos | Coordinatore del go-live | | |
| Luíza Fernandes de Carvalho | Fiscale e Tributario | | |
| Renata Albuquerque | Architettura di Soluzioni | | |
| Cláudia Regina Monteiro | Responsabile finanziaria, CPS1 | | |

Il go richiede tutte e quattro le firme. Basta un no-go per tornare indietro.
