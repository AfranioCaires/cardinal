---
title: Manual de operação
description: Passos e comandos
aesthetic: especime
category: operations
kind: Manual de operação
name: Reprocessar a fila de emissão
code: RB-FAT-006
version: 0.1
---

::toc

::pagebreak

# Quando usar

O que fazer quando notas ficam presas em Em emissão: diagnosticar, pausar, reprocessar e avisar o Fiscal.

| Item | Valor |
|---|---|
| Sinal | fila_nfe_idade acima de 120 s por 5 min, ou o Fiscal relata nota parada. |
| Pré-requisitos | Acesso ao bastion, papel fat-operador no RabbitMQ, VPN da matriz. |
| Dono | Engenharia de Plataforma, plantão 24 h. |
| Último ensaio | Game day de 14.11.2026. |

# Diagnóstico

## Ver o tamanho e a idade da fila

```sh
rabbitmqadmin list queues name messages consumers | grep nfe
```

## Ver se o Emissor está recusando mensagens

```sh
kubectl -n faturamento logs deploy/emissor-nfe --since=15m | grep -c rejeitada
```

# Reprocessar notas presas

## Pausar o consumo

Só se o Emissor estiver recusando mensagens.

```sh
kubectl -n faturamento scale deploy/emissor-nfe --replicas=0
```

## Devolver as mensagens recusadas à fila

```sh
fat-ops dlq replay --from nfe.emitir.dlq --to nfe.emitir --limit 2000
```

## Retomar o consumo

Acompanhar até a fila esvaziar.

```sh
kubectl -n faturamento scale deploy/emissor-nfe --replicas=3
fat-ops fila watch nfe.emitir --ate-vazia
```

# Alertas

| Alerta | Limite | O que indica |
|---|---|---|
| fila_nfe_idade | 120 s | Mensagens paradas na fila. |
| fila_nfe_dlq | 1 msg | O Emissor recusou alguma mensagem. |
| emissor_rejeicao_taxa | 2% | A SEFAZ está rejeitando notas. |
| sefaz_latencia_p95 | 20 s | A SEFAZ está lenta. |
| certificado_a1_expira | 30 dias | O certificado de uma filial vai vencer. |

# Contatos

| Contato | Quando chamar |
|---|---|
| Plantão Plataforma | Sempre. |
| Luíza Fernandes de Carvalho, Fiscal | Mais de 100 notas presas. |
| Suporte SEFAZ-SP | Rejeição em massa sem mudança nossa. |

# Depois

- Registrar no canal #fat-incidentes quantas mensagens voltaram e quantas foram rejeitadas de novo.
- Mais de 100 notas presas por mais de 30 minutos viram incidente **SEV-2**, com relatório.
