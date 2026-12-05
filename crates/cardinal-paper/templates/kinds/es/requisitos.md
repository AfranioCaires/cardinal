---
title: Requisitos
description: Requisitos con criterios
aesthetic: especime
category: architecture
kind: Requisitos
name: Requisitos de la sucursal Recife
code: REQ-REC-001
version: 0.1
---

::toc

::pagebreak

# Objetivo y alcance

Qué necesita hacer Facturación ERP para que la sucursal Recife emita a partir de febrero de 2027, y cómo sabremos que lo hace.

> Recife emite la primera nota el 1.º de febrero de 2027.

## Dentro del alcance

- Emisión de NF-e modelo 55 en Pernambuco.
- ICMS-ST en las ventas de São Paulo a Pernambuco.
- Portal Fiscal con la sucursal en cada nota.
- XML autorizado para el estudio contable.

## Fuera del alcance

| Ítem | Motivo | Cuándo |
|---|---|---|
| NFC-e en mostrador | Recife no vende en mostrador hasta 2028. | Sin fecha |
| CT-e propio | Transporte tercerizado. | Reevaluar en 2027 |
| Historial en Protheus | Queda en Protheus; el portal muestra solo notas nuevas. | No se hará |

# Partes interesadas

| Rol | Persona | Interés |
|---|---|---|
| Arquitectura | Renata Albuquerque | Relevamiento y validación técnica. |
| Fiscal | Luíza Fernandes de Carvalho | Reglas de ICMS-ST y serie. |
| Sucursal Recife | Gerencia local | Fecha de inicio y capacitación. |

# Requisitos funcionales

| ID | Requisito | Prioridad | Criterio de aceptación |
|---|---|---|---|
| RF-01 | Emitir NF-e por la sucursal Recife con serie propia. | Alta | Nota autorizada en homologación PE con serie 1. |
| RF-02 | Calcular ICMS-ST para productos provenientes de SP con destino a PE. | Alta | Valores iguales a los de la planilla de Fiscal en 50 notas. |
| RF-03 | Mostrar en el portal la sucursal emisora en cada nota. | Media | Filtro por sucursal en la lista de notas. |
| RF-04 | Reemitir la nota rechazada sin volver a digitar el pedido. | Alta | Rechazo 539 resuelto con un clic. |
| RF-05 | Exportar el XML autorizado para el estudio contable. | Baja | Archivo diario por SFTP a las 06:00. |

# Requisitos no funcionales

| ID | Requisito | Prioridad | Criterio de aceptación |
|---|---|---|---|
| RNF-01 | Autorización en hasta 30 s en el p95 fuera de los cierres. | Alta | Medido durante 14 días seguidos. |
| RNF-02 | Ninguna solicitud del portal espera a la SEFAZ. | Alta | Prueba de carga con la SEFAZ simulada a 40 s. |
| RNF-03 | Certificado A1 de Recife en la bóveda, nunca en disco. | Alta | Revisión de seguridad firmada. |

# Prioridad

**Alta** bloquea la entrada en producción; **Media** entra hasta 30 días después; **Baja** va al backlog de la sucursal.

# Glosario

| Término | Definición |
|---|---|
| NF-e | Nota fiscal electrónica, modelo 55. |
| ICMS-ST | ICMS por sustitución tributaria, recaudado por quien vende. |
| SEFAZ | Secretaría de Hacienda del estado, que autoriza las notas. |
