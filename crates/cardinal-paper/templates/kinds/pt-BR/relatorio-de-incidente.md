---
title: Relatório de incidente
description: Impacto, linha do tempo, ações
aesthetic: especime
category: operations
kind: Relatório de incidente
name: Notas presas em emissão
code: INC-2026-118
version: 0.1
---

| Severidade | Data | Duração | Plantão |
|---|---|---|---|
| SEV-2 | 03.12.2026 | 47 min | Thiago Nogueira Bastos |

# Resumo

Uma versão da API mandou a série da nota como texto; o Emissor recusou em silêncio e a fila parou por 47 minutos. Nenhuma nota de Campinas foi emitida nesse intervalo.

> Sem culpados: este relatório descreve sistemas e decisões, não pessoas.

# Impacto

| Medida | Valor |
|---|---|
| Pedidos afetados | 1.284 |
| Notas autorizadas depois do reprocessamento | 1.191 |
| Mensagens descartadas por duplicidade | 93 |
| Cargas que saíram atrasadas | 37 |

# Linha do tempo

| Hora | Evento |
|---|---|
| 13:58 | Deploy da API de Faturamento 4.18.0 em Campinas. |
| 14:06 | Primeira nota fica em Em emissão por mais de 5 min. |
| 14:11 | O alerta fila_nfe_idade acima de 300 s dispara para o plantão. |
| 14:14 | O plantão confirma: o Emissor rejeita a mensagem e não faz ack. |
| 14:19 | Incidente aberto, SEV-2. Fiscal avisado. |
| 14:26 | Causa achada: campo serie enviado como texto pela 4.18.0. |
| 14:31 | Rollback para 4.17.2 iniciado. |
| 14:38 | **Rollback concluído; novas notas emitem normalmente.** |
| 14:45 | Reprocessamento das 1.284 mensagens presas (RB-FAT-006). |
| 14:53 | Fila vazia. 1.191 notas autorizadas, 93 descartadas por duplicidade. |

# Causa raiz

A versão 4.18.0 trocou o serializador e passou a mandar "serie": "1" em vez de "serie": 1. O Emissor rejeitou a mensagem sem fila de mensagens mortas, então nada apareceu nos erros.

O teste de contrato entre API e Emissor **não existia**; o teste de unidade usava o mesmo serializador nos dois lados.

# Ações

| Nº | Ação | Responsável | Prazo | Status |
|---|---|---|---|---|
| 1 | Fila de mensagens mortas para nfe.emitir. | Thiago N. Bastos | 10 dez. | Concluída |
| 2 | Teste de contrato API ↔ Emissor no CI. | Renata Albuquerque | 17 dez. | Em andamento |
| 3 | Alerta de idade da fila em 120 s, não 300 s. | Thiago N. Bastos | 6 dez. | Concluída |
| 4 | Deploy canário só em Campinas por 30 min. | Felipe Sant’Anna | 20 dez. | Aberta |
| 5 | Aviso ao Fiscal acima de 100 notas presas. | Luíza F. de Carvalho | 13 dez. | Aberta |
| 6 | Revisar a ADR-007 com o caso de mensagem rejeitada. | Renata Albuquerque | 15 dez. | Aberta |

# O que funcionou

- O rollback levou 7 minutos, como o runbook previa.
- O reprocessamento não duplicou nenhuma nota, graças à chave idempotente da ADR-007.
- O Fiscal foi avisado antes de o primeiro cliente ligar.
