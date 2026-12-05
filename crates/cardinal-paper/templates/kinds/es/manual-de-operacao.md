---
title: Manual de operación
description: Pasos y comandos
aesthetic: especime
category: operations
kind: Manual de operación
name: Reprocesar la cola de emisión
code: RB-FAT-006
version: 0.1
---

::toc

::pagebreak

# Cuándo usarlo

Qué hacer cuando hay notas atascadas en En emisión: diagnosticar, pausar, reprocesar y avisar a Fiscal.

| Ítem | Valor |
|---|---|
| Señal | fila_nfe_idade por encima de 120 s durante 5 min, o Fiscal reporta una nota detenida. |
| Requisitos previos | Acceso al bastion, rol fat-operador en RabbitMQ, VPN de la casa matriz. |
| Responsable | Ingeniería de Plataforma, guardia 24 h. |
| Último ensayo | Game day del 14.11.2026. |

# Diagnóstico

## Ver el tamaño y la antigüedad de la cola

```sh
rabbitmqadmin list queues name messages consumers | grep nfe
```

## Ver si el Emisor está rechazando mensajes

```sh
kubectl -n faturamento logs deploy/emissor-nfe --since=15m | grep -c rejeitada
```

# Reprocesar notas atascadas

## Pausar el consumo

Solo si el Emisor está rechazando mensajes.

```sh
kubectl -n faturamento scale deploy/emissor-nfe --replicas=0
```

## Devolver los mensajes rechazados a la cola

```sh
fat-ops dlq replay --from nfe.emitir.dlq --to nfe.emitir --limit 2000
```

## Reanudar el consumo

Seguir hasta que la cola se vacíe.

```sh
kubectl -n faturamento scale deploy/emissor-nfe --replicas=3
fat-ops fila watch nfe.emitir --ate-vazia
```

# Alertas

| Alerta | Umbral | Qué indica |
|---|---|---|
| fila_nfe_idade | 120 s | Mensajes detenidos en la cola. |
| fila_nfe_dlq | 1 msg | El Emisor rechazó algún mensaje. |
| emissor_rejeicao_taxa | 2% | La SEFAZ está rechazando notas. |
| sefaz_latencia_p95 | 20 s | La SEFAZ está lenta. |
| certificado_a1_expira | 30 días | El certificado de una sucursal está por vencer. |

# Contactos

| Contacto | Cuándo llamar |
|---|---|
| Guardia de Plataforma | Siempre. |
| Luíza Fernandes de Carvalho, Fiscal | Más de 100 notas atascadas. |
| Soporte SEFAZ-SP | Rechazo masivo sin cambios de nuestra parte. |

# Después

- Registrar en el canal #fat-incidentes cuántos mensajes volvieron y cuántos fueron rechazados otra vez.
- Más de 100 notas atascadas por más de 30 minutos se convierten en incidente **SEV-2**, con informe.
