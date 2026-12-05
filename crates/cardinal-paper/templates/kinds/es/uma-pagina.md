---
title: Una página
description: Ocho celdas en una hoja
aesthetic: especime
category: decisions
kind: Canvas de propuesta
name: Conciliación de Pix en tiempo real
code: CNV-2026-031
version: 0.1
numbering: false
---

Una página para el comité del 9 de diciembre: cambiar el archivo del día siguiente por los webhooks Pix del banco y dar de baja cada cobro en minutos.

## 01 Problema

El Pix recibido solo aparece en Facturación al día siguiente, cuando el archivo de retorno llega a las 06:10. En noviembre, **1.912 de 50.317** cobros (3,8%) cayeron en la cola de divergencias.

## 02 Propuesta

Recibir el webhook Pix en la API de Facturación y cruzarlo con el cobro por el txid. Lo que no coincida en 15 minutos va a divergencias con el motivo; el archivo diario pasa a ser verificación.

## 03 Métricas

| Métrica | Hoy | Meta |
|---|---|---|
| Del pago a la baja | 18 h | 2 min |
| Divergencia | 3,8% | < 1% |
| Liberaciones manuales por mes | 640 | 0 |

## 04 Riesgos

- El banco reenvía el webhook hasta 5 veces; sin clave por endToEndId la baja se duplica.
- El Pix pagado por un tercero sigue yendo a divergencias.
- El certificado mTLS del webhook vence el 14.03.2027.

## 05 Fuera del alcance

Devolución de Pix por MED, otros bancos y cambios en el portal del cliente.

## 06 Costo y plazo

**3 semanas, 2 personas.** Sin licencia nueva. Piloto en Campinas el 13.01.2027.

## 07 Decisión

- Aprobar tal como está.
- Aprobar solo el piloto en Campinas.
- Revisar en el primer trimestre de 2027.

## 08 Responsables

| Parte | Responsable |
|---|---|
| Propuesta | Renata Albuquerque |
| API y webhook | Thiago Nogueira Bastos |
| Regla fiscal | Luíza Fernandes de Carvalho |
| Tesorería | Débora Kamimura Santos |
