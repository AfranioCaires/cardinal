---
title: Propuesta técnica (RFC)
description: Problema, propuesta, fases
aesthetic: especime
category: architecture
kind: Propuesta técnica
name: Conciliación de Pix en tiempo real
code: RFC-023
version: 0.1
---

::toc

::pagebreak

# Resumen

Reemplazar el lote nocturno de conciliación (ADR-009) por eventos del PSP, para que el pedido pagado se convierta en nota en minutos. Comentarios hasta el **12 de diciembre de 2026**; decisión en el comité del 15 de diciembre. Si se acepta, esta propuesta sustituye a la ADR-009.

# Problema

El Pix recibido solo aparece en Facturación al día siguiente, cuando el archivo de retorno del banco llega a las 06:10. Hasta entonces el pedido queda en Esperando pago y Comercial lo libera a mano.

| Indicador | Hoy | Fuente |
|---|---|---|
| Tiempo entre pago y baja | 18 h | Conciliador, nov. 2026 |
| Cobros con divergencia | 3,8% | Conciliador, nov. 2026 |
| Liberaciones manuales por mes | 640 | Comercial |

# Propuesta

Recibir el webhook Pix del banco en la API de Facturación, guardarlo en pix_recebido y cruzarlo con el cobro por el txid generado en la emisión. Lo que no coincida en 15 minutos va a la cola de divergencias con el motivo. El archivo del día siguiente sigue llegando y pasa a ser verificación, no fuente.

## Cómo funciona

::diagram

## Qué no cambia

- El cierre contable diario sigue leyendo la tabla de bajas.
- El portal del cliente no cambia.
- Las devoluciones por MED siguen siendo manuales.

# Plan en fases

| Fase | Cuándo | Qué ocurre |
|---|---|---|
| 1. Sombra | ene. 2027, 3 semanas | El webhook escribe en paralelo; el lote nocturno sigue vigente. Medir la divergencia. |
| 2. Campinas | feb. 2027, 2 semanas | Conciliación por evento en la sucursal Campinas; el lote pasa a ser solo verificación. |
| 3. Todas | mar. 2027, 2 semanas | Entra Recife; el lote se apaga tras 30 días sin divergencia. |

# Alternativas

| Alternativa | Por qué no |
|---|---|
| Ejecutar el lote cada hora | El banco cobra por archivo y la divergencia sigue igual. |
| Consultar la API del banco cada minuto | Límite de 600 llamadas por hora; no cabe en el cierre. |

# Preguntas abiertas

| N.º | Pregunta | Quién responde |
|---|---|---|
| 1 | ¿El PSP garantiza entrega al menos una vez? ¿Necesitamos idempotencia por endToEndId? | Thiago Nogueira Bastos |
| 2 | ¿Un Pix devuelto después de la nota autorizada se convierte en cancelación o en nota de devolución? | Luíza Fernandes de Carvalho |
| 3 | ¿Cuánto tiempo puede estar caído el webhook antes de que el lote vuelva a regir? | Thiago Nogueira Bastos |
| 4 | ¿La conciliación por evento cambia el cierre contable diario? | Cláudia Regina Monteiro |
| 5 | ¿Los secretos del webhook quedan en la misma bóveda que el certificado A1? | Felipe Sant’Anna |

# Revisores

| Revisor | Área | Estado |
|---|---|---|
| Renata Albuquerque | Arquitectura | Aprobado |
| Luíza Fernandes de Carvalho | Fiscal | Pidió cambios |
| Marcos Vinícius Pereira | Datos | Aprobado |
| Cláudia Regina Monteiro | Finanzas | Aprobado |
| Felipe Sant’Anna | Seguridad | Pendiente |
