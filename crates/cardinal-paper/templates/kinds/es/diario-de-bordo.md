---
title: Bitácora
description: Entradas fechadas, la más nueva arriba
aesthetic: especime
category: operations
kind: Bitácora
name: Bitácora del proyecto Facturación ERP
code: DIA-FAT
version: 0.1
---

Una entrada por cada día en que algo cambió: qué ocurrió, qué se decidió, qué se trabó. La más nueva arriba; nada se borra, se corrige con otra entrada.

| Desde el 1 sep. 2026 | Total |
|---|---|
| Entradas | 142 |
| Decisiones | 23 |
| Bloqueos | 11, dos abiertos |
| Hitos | 9 |
| Incidentes | 4 |

# Diciembre de 2026

## 04.12 · Nota

*Renata Albuquerque, 17:40.* Documento de arquitectura DOC-ARQ-014 en la versión 1.3, con el modelo revisado para Recife. Revisión del comité fijada para el 11 de diciembre.

## 03.12 · Incidente

*Thiago Nogueira Bastos, 15:10.* Notas atascadas en emisión por 47 minutos después del despliegue 4.18.0 en Campinas. Rollback a las 14:38; 1.284 mensajes reprocesados. Informe en INC-2026-118.

## 02.12 · Decisión

*Comité de arquitectura, 11:05.* **ADR-011 aceptada:** evento_sefaz pasa a estar particionada por mes a partir de enero de 2027. Cuatro votos a favor, ninguno en contra.

## 02.12 · Bloqueo

*Marcos Vinícius Pereira, 09:30.* La carga de prueba se detuvo en el 61%: 1.137 clientes duplicados en el maestro. Esperando a Datos Maestros hasta el 20 de diciembre.

## 01.12 · Hito

*Thiago Nogueira Bastos, 18:20.* Emisor NF-e 4.17.2 en producción en las dos sucursales. Primera semana completa sin rechazo por duplicidad.

# Noviembre de 2026

## 30.11 · Hito

*Thiago Nogueira Bastos, 19:05.* Cierre de noviembre sin notas atascadas. Pico de 9.870 notas por hora a las 16 h.

## 25.11 · Nota

*Renata Albuquerque, 14:00.* Pre-mortem de la migración con ocho personas. Tres causas probables registradas en FAQ-MIG-002.

## 18.11 · Decisión

*Comité de arquitectura, 11:30.* **ADR-007 aceptada:** la emisión pasa por una cola idempotente.

| Revisor | Voto | Salvedad |
|---|---|---|
| Renata Albuquerque | A favor | — |
| Thiago Nogueira Bastos | A favor | — |
| Luíza Fernandes de Carvalho | A favor | Guardar la clave por 90 días, no 30. |
| Felipe Sant’Anna | Abstención | No vio la prueba de carga. |

## 17.11 · Nota

*Luíza Fernandes de Carvalho, 17:00.* El contador externo confirmó que la serie 1 continúa después del corte; nada cambia en el SPED.
