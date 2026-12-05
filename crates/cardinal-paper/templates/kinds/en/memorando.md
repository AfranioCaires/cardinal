---
title: Narrative memo
description: Summary first, prose without bullets, notes at the end
aesthetic: especime
category: architecture
kind: Memo
name: Why rewrite the NF-e issuer
code: MEMO-2026-017
version: 0.1
numbering: false
---

| From | To | Reading time |
|---|---|---|
| Thiago Nogueira Bastos, Platform | Architecture committee and finance leadership | 20 minutes, before the meeting |

**The NF-e issuer we have used since 2014 is a program that only one vendor knows how to change, runs on a single machine in Campinas and rejected 11.4% of November's invoices on the first attempt (1). We propose rewriting it as a Billing ERP service in four months, for about R$ 310 thousand (2), and shutting down the old one on June 30, 2027.** The rest of this memo explains why patching costs more, what changes for those who issue invoices and what can go wrong.

# What we have today

The issuer receives a text file per invoice from Protheus, builds the XML, signs it with the A1 certificate installed on the machine itself and sends it to SEFAZ-SP. When SEFAZ is slow, the program waits; when it returns a timeout, it tries again without knowing whether the first attempt was authorized. That is how the duplicate rejections that Tax fixes by hand every Monday are born.

None of these failures is exotic. What makes them expensive is that every fix goes through the vendor, who bills by the hour and responds within ten business days (3). The cost that does not show up on the invoice is Tax's: in November, 214 shipments left Campinas after the agreed time because of a stalled invoice (4).

# Why now

Three deadlines meet in the first half of 2027: the Recife branch starts billing in February, the technical note on IBS and CBS takes effect in April and the vendor contract expires in June (5). Any one of them alone would already call for a change to the issuer; all three together make patching the most expensive option.

::diagram

# What changes for those who issue

For the billing clerk, almost nothing on screen. The difference shows when something goes wrong: the rejected invoice stops vanishing into a log that only the vendor reads and instead stays in Rejected in the Fiscal Portal, with SEFAZ's code and text.

For Tax, Monday changes. Duplicates cease to exist, because every issuance carries a key that the service checks before resending. The roughly six hours a week spent fixing invoices by hand go to reconciling SPED (6).

# What can go wrong

The biggest risk is not technical. For four months the old and the new issuer coexist, and Tax needs to know, invoice by invoice, which of the two issued it. We propose that Recife starts on the new service right away and that Campinas migrates by series, beginning with series 2, which only issues transfers between branches.

---

# Notes

1. First-attempt rejections, November 2026: 5,931 of 52,024.
2. Detailed budget in appendix B; 62% is in-house people.
3. Vendor tickets in 2026: 23 opened, 14 closed, median of 8 business days.
4. Shipments delayed by a stalled invoice, November 2026: 214 of 3,106.
5. Support contract no. 2019/044, renewed for 12 months on 30.06.2026.
6. Estimate by Luíza Fernandes de Carvalho, October and November 2026.
