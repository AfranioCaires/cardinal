---
title: Presentación
description: Una idea por página, frase y número
aesthetic: especime
category: presentations
kind: Presentación
name: Revisión trimestral de arquitectura
code: RTA-2026-Q4
version: 0.1
numbering: false
---

# Las cinco ideas

1. La cola sostuvo el cierre de noviembre.
2. Recife cabe en lo que ya tenemos.
3. El emisor antiguo cuesta más que uno nuevo.
4. Tres riesgos para el primer trimestre.
5. Lo que le pedimos al comité.

| Presenta | Con | Dónde |
|---|---|---|
| Renata Albuquerque, Arquitectura de Soluciones | Thiago Nogueira Bastos y Marcos Vinícius Pereira | Sala 3, 14:00, 40 minutos |

::pagebreak

# La cola sostuvo el cierre de noviembre.

Desde la ADR-007, una SEFAZ lenta ya no traba el portal: la nota espera en la cola, no quien factura.

| p95 hasta la nota, octubre | p95 hasta la nota, noviembre | Notas perdidas |
|---|---|---|
| 41 s | **6,2 s** | 0 de 52.024 |

::pagebreak

# Recife cabe en lo que ya tenemos.

El ensayo del 27 de noviembre simuló el volumen de las dos sucursales: 12.400 notas por hora, con p95 de 6,2 s. Ninguna máquina nueva.

| Notas por hora en el ensayo | Pico real de noviembre | Margen |
|---|---|---|
| 12.400 | 9.870 | 26% |

::pagebreak

# El emisor antiguo cuesta más que uno nuevo.

Sumando la nota técnica de abril, la segunda sucursal y la bóveda de claves, el parche supera el costo de la reescritura antes de septiembre.

| Parchear | Reescribir | Plazo |
|---|---|---|
| R$ 340 mil en 2027 | R$ 310 mil | 4 meses |

::pagebreak

# Tres riesgos para el primer trimestre.

1. Que la carga de 5 años de XML no termine en la ventana del domingo.
2. Que la comisión de febrero se calcule sin las notas nuevas.
3. Que el certificado de Recife quede instalado solo en el servidor viejo.

::pagebreak

# Lo que le pedimos al comité.

> Aprobar la reescritura del emisor, con inicio el 6 de enero y el antiguo apagado el 30 de junio de 2027.
