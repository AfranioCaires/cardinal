---
title: Piano di migrazione
description: Fasi, script, rollback
aesthetic: especime
category: database
kind: Piano di migrazione
name: Partizionare evento_sefaz
code: MIG-2026-04
version: 0.1
---

::toc

::pagebreak

# Obiettivo

Eseguire l'ADR-011: creare la tabella partizionata, copiare 2,1 milioni di eventi e scambiare i nomi entro la finestra di sabato, senza perdere nessun evento della SEFAZ.

# Finestra e responsabili

| Voce | Valore |
|---|---|
| Finestra | 13.12.2026, dalle 02:00 alle 04:00 |
| Responsabile | Marcos Vinícius Pereira |
| Esecuzione | Thiago Nogueira Bastos |
| Emissione durante la finestra | In contingenza (RB-FAT-006) |
| Prova in collaudo | 06.12.2026, 1 h 12 min |

# Fasi

| Fase | Cosa fa | Stima | Script |
|---|---|---|---|
| 1 | Mettere in pausa la coda nfe.emitir | 1 min | — |
| 2 | Backup di evento_sefaz | 15 min | 02_backup.sh |
| 3 | Creare la tabella partizionata | 2 min | 03_criar.sql |
| 4 | Copiare gli eventi | 48 min | 04_copiar.sql |
| 5 | Scambiare i nomi | 1 min | 05_trocar.sql |
| 6 | Verificare | 10 min | 06_conferir.sql |
| 7 | Riprendere la coda | 1 min | — |

## Creare la tabella partizionata

```sql
BEGIN;
CREATE TABLE evento_sefaz_p (LIKE evento_sefaz INCLUDING ALL)
  PARTITION BY RANGE (recebido_em);
SELECT partman.create_parent('public.evento_sefaz_p', 'recebido_em',
  'native', 'monthly', p_premake := 3);
COMMIT;
```

## Copiare gli eventi

```sql
INSERT INTO evento_sefaz_p
SELECT * FROM evento_sefaz
WHERE recebido_em >= '2021-12-01';
ANALYZE evento_sefaz_p;
```

## Scambiare i nomi

```sql
BEGIN;
LOCK TABLE evento_sefaz IN ACCESS EXCLUSIVE MODE;
ALTER TABLE evento_sefaz RENAME TO evento_sefaz_antiga;
ALTER TABLE evento_sefaz_p RENAME TO evento_sefaz;
COMMIT;
```

# Verifica

| Controllo | Atteso | Prova del 6 dic. |
|---|---|---|
| COUNT(*) uguale nelle due tabelle | 2.104.388 | 2.104.388 |
| Partizioni create | 61 | 61 |
| Query del portale, p95 | < 60 ms | 41 ms |

# Rollback

Fino alla fase 5 basta **eliminare** evento_sefaz_p. Dopo, rinominare di nuovo; la vecchia tabella resta per 14 giorni prima di essere cancellata.

```sql
ALTER TABLE evento_sefaz RENAME TO evento_sefaz_p;
ALTER TABLE evento_sefaz_antiga RENAME TO evento_sefaz;
```

# Comunicazione

- Avviso al Fiscale e alla spedizione il giovedì precedente.
- Messaggio nel canale #fat-mudancas all'apertura e alla chiusura della finestra.
- Esito della verifica allegato alla modifica GMUD-2026-0198.
