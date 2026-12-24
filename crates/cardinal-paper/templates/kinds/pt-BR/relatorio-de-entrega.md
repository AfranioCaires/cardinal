---
title: Relatório de entrega
description: Escopo, decisões, qualidade, aceite
aesthetic: especime
category: operations
kind: Relatório de entrega
name: Novo emissor de NF-e
code: ENT-FAT-2027-01
version: 0.1
---

::toc

::pagebreak

# Resumo

O novo Emissor NF-e está em produção em Campinas desde **14 de janeiro de 2027** e substitui a emissão feita dentro do Protheus. No primeiro fechamento, emitiu 9.870 notas por hora no pico, sem nota presa. Recife entra na próxima fase.

| Item | Valor |
|---|---|
| Período | 05.10.2026 a 29.01.2027 |
| Versão entregue | 4.19.0 |
| Responsável | Renata Albuquerque |
| Situação | Entregue, com ressalvas |

# O que foi entregue

- Emissão por fila idempotente, com reenvio seguro depois de tempo esgotado.
- Portal Fiscal com consulta e reemissão de notas.
- Alarmes de idade da fila e de mensagens recusadas, com o runbook RB-FAT-006.
- Migração de 2,1 milhões de eventos da SEFAZ sem perda.

# Escopo e plano

| Entrega | Planejado | Realizado | Situação |
|---|---|---|---|
| Emissor em Campinas | 13.01 | 14.01 | Entregue |
| Portal Fiscal | 13.01 | 14.01 | Entregue |
| Cancelamento pelo Portal | 13.01 | — | Adiado para a fase 2 |
| Filial Recife | fev. 2027 | — | Fora desta entrega |
| Fila de mensagens mortas | não previsto | 10.12 | Incluído depois do INC-2026-118 |

# Decisões

::adr

> *ADR-007 · Fila de emissão idempotente.* Cada emissão leva uma chave gravada antes da chamada à SEFAZ; um reenvio consulta o protocolo em vez de emitir de novo.

> *ADR-011 · Particionar eventos da SEFAZ por mês.* Mantém a consulta do Portal rápida e torna o arquivamento de 5 anos um comando.

# Arquitetura entregue

A API grava a nota e publica na fila; o Emissor consome, assina o XML e chama a SEFAZ. O diagrama acompanha o modelo do projeto.

::diagram

# Modelo de dados

::diagram

::entities

# Qualidade e testes

::check

| Verificação | Meta | Resultado |
|---|---|---|
| Ensaio de carga | 12.000 notas/h | 12.400 notas/h, p95 de 6,2 s |
| Testes de contrato API ↔ Emissor | todos no CI | 38 de 38 passando |
| Notas duplicadas no fechamento | 0 | 0 |
| Tempo de rollback ensaiado | até 10 min | 7 min |

# Problemas conhecidos

| Nº | Problema | Contorno | Prazo |
|---|---|---|---|
| 1 | SEFAZ-SP acima de 40 s atrasa a confirmação na tela. | O Portal mostra Em emissão e atualiza sozinho. | Sem prazo, depende da SEFAZ |
| 2 | Cancelamento ainda é feito no Protheus. | O Fiscal segue o procedimento antigo. | 26.02.2027 |
| 3 | Alerta do certificado A1 só chega por e-mail. | Conferência semanal na segunda-feira. | 12.02.2027 |

# Próximos passos

1. Cancelamento pelo Portal Fiscal, até 26 de fevereiro.
2. Recife em produção antes do pico de volume, com um ensaio de 15 mil notas por hora.
3. Desligar o emissor antigo do Protheus depois de 30 dias sem uso.

# Aceite

| Nome | Papel | Data | Parecer |
|---|---|---|---|
| Cláudia Regina Monteiro | Patrocinadora | | |
| Luíza Fernandes de Carvalho | Fiscal e Tributário | | |
| Thiago Nogueira Bastos | Operação | | |
| Renata Albuquerque | Responsável pela entrega | | |

O aceite com ressalvas registra cada ressalva como item nos próximos passos.
