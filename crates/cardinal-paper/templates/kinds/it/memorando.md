---
title: Memorandum narrativo
description: Sintesi per prima, prosa senza elenchi, note in fondo
aesthetic: especime
category: architecture
kind: Memorandum
name: Perché riscrivere l'emittente di NF-e
code: MEMO-2026-017
version: 0.1
numbering: false
---

| Da | A | Lettura |
|---|---|---|
| Thiago Nogueira Bastos, Piattaforma | Comitato di architettura e direzione finanziaria | 20 minuti, prima della riunione |

**L'emittente di NF-e che usiamo dal 2014 è un programma che solo un fornitore sa modificare, gira su un'unica macchina a Campinas e a novembre ha rifiutato l'11,4% delle note al primo tentativo (1). Proponiamo di riscriverlo come servizio della Fatturazione ERP in quattro mesi, per circa R$ 310 mila (2), e di spegnere quello vecchio il 30 giugno 2027.** Il resto di questo memorandum spiega perché rattoppare costa di più, cosa cambia per chi emette le note e cosa può andare storto.

# Cosa abbiamo oggi

L'emittente riceve da Protheus un file di testo per ogni nota, costruisce l'XML, firma con il certificato A1 installato sulla macchina stessa e invia alla SEFAZ-SP. Quando la SEFAZ è lenta, il programma aspetta; quando restituisce un timeout, riprova senza sapere se il primo tentativo sia stato autorizzato. È così che nascono i rifiuti per duplicazione che il Fiscale corregge a mano ogni lunedì.

Nessuno di questi difetti è esotico. Ciò che li rende costosi è che ogni correzione passa dal fornitore, che fattura a ore e risponde entro dieci giorni lavorativi (3). Il costo che non compare in fattura è quello del Fiscale: a novembre 214 carichi sono partiti da Campinas dopo l'orario concordato a causa di una nota ferma (4).

# Perché adesso

Tre scadenze si incontrano nel primo semestre del 2027: la filiale di Recife inizia a fatturare a febbraio, la nota tecnica su IBS e CBS vale da aprile e il contratto con il fornitore scade a giugno (5). Ognuna di esse, da sola, richiederebbe già un intervento sull'emittente; tutte e tre insieme rendono il rattoppo l'opzione più costosa.

::diagram

# Cosa cambia per chi emette

Per chi fattura, quasi nulla a schermo. La differenza si vede quando qualcosa va storto: la nota rifiutata smette di sparire in un log che legge solo il fornitore e resta in Rifiutata nel Portale Fiscale, con il codice e il testo della SEFAZ.

Per il Fiscale cambia il lunedì. Le duplicazioni scompaiono, perché ogni emissione porta una chiave che il servizio consulta prima di reinviare. Le circa sei ore a settimana spese a correggere le note a mano passano alla verifica dello SPED (6).

# Cosa può andare storto

Il rischio maggiore non è tecnico. Per quattro mesi l'emittente vecchio e quello nuovo convivono, e il Fiscale deve sapere, nota per nota, quale dei due l'ha emessa. Proponiamo che Recife parta direttamente sul servizio nuovo e che Campinas migri per serie, cominciando dalla serie 2, che emette solo trasferimenti tra filiali.

---

# Note

1. Rifiuti al primo tentativo, novembre 2026: 5.931 su 52.024.
2. Preventivo dettagliato nell'allegato B; il 62% è personale interno.
3. Ticket con il fornitore nel 2026: 23 aperti, 14 chiusi, mediana di 8 giorni lavorativi.
4. Carichi in ritardo per nota ferma, novembre 2026: 214 su 3.106.
5. Contratto di supporto n. 2019/044, rinnovato per 12 mesi il 30.06.2026.
6. Stima di Luíza Fernandes de Carvalho, ottobre e novembre 2026.
