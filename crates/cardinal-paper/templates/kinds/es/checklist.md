---
title: Checklist
description: Campos, ítems con evidencia y firmas
aesthetic: especime
category: operations
kind: Checklist
name: Checklist de go-live de Facturación
code: CHK-FAT-GL
version: 0.1
---

| Campo | Valor |
|---|---|
| Sucursal | Campinas (CPS1) |
| Ventana | 13.01.2027, de 22:00 a 02:00 |
| Versión | 4.19.0 |
| Coordinador | Thiago Nogueira Bastos |
| Guardia fiscal | Luíza Fernandes de Carvalho |
| Cambio | GMUD-2027-0042 |

# Antes de la ventana

| N.º | Ítem | Quién | Cuándo | Evidencia |
|---|---|---|---|---|
| 1.1 | Ensayo completo en homologación con la base del 30.12.2026. | MVP | 08.01 16:20 | 3 h 12 min |
| 1.2 | Certificado A1 de CPS1 instalado en el Emisor y vigente. | TNB | 09.01 10:05 | Vence el 22.09.2027 |
| 1.3 | Comunicado a los vendedores internos y a despacho. | DKS | 09.01 11:40 | Correo del 09.01 |
| 1.4 | Protheus en modo solo lectura desde las 21:30. | | | |
| 1.5 | Respaldo completo de la base y prueba de restauración. | | | |

# Apertura de la ventana

| N.º | Ítem | Quién | Cuándo | Evidencia |
|---|---|---|---|---|
| 2.1 | Cola nfe.emitir vacía y Emisor antiguo detenido. | | | |
| 2.2 | Migración aplicada; conteo de notas igual en las dos bases. | | | |
| 2.3 | Certificado leído de la bóveda por el Emisor nuevo. | | | |
| 2.4 | Primera nota de prueba autorizada y cancelada. | | | |

# Validación

| N.º | Medir | Valor leído | Esperado |
|---|---|---|---|
| 3.1 | Notas autorizadas en la primera hora. | | ≥ 300 |
| 3.2 | p95 del pedido cerrado hasta la nota autorizada. | | ≤ 10 s |
| 3.3 | Mensajes en nfe.emitir.dlq. | | 0 |
| 3.4 | Rechazos por duplicidad en la SEFAZ-SP. | | 0 |

# Criterios de vuelta atrás

Si ocurre **cualquiera** de los siguientes puntos hasta las 01:30, el coordinador ejecuta el rollback y Protheus vuelve a emitir.

- Más de 20 notas en En emisión por más de 5 minutos.
- Cualquier rechazo por duplicidad o número repetido.
- Portal Fiscal fuera de servicio por más de 10 minutos.
- Protheus recibió un pedido nuevo después de las 21:30.

# Firmas

| Nombre | Rol | Fecha y hora | Ir o no ir |
|---|---|---|---|
| Thiago Nogueira Bastos | Coordinador del go-live | | |
| Luíza Fernandes de Carvalho | Fiscal y Tributario | | |
| Renata Albuquerque | Arquitectura de Soluciones | | |
| Cláudia Regina Monteiro | Gerente financiera, CPS1 | | |

Ir exige las cuatro firmas. Un no ir basta para volver atrás.
