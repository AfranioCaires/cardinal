---
title: Memorando narrativo
description: Resumen primero, prosa sin viñetas, notas al final
aesthetic: especime
category: architecture
kind: Memorando
name: Por qué reescribir el emisor de NF-e
code: MEMO-2026-017
version: 0.1
numbering: false
---

| De | Para | Lectura |
|---|---|---|
| Thiago Nogueira Bastos, Plataforma | Comité de arquitectura y dirección financiera | 20 minutos, antes de la reunión |

**El emisor de NF-e que usamos desde 2014 es un programa que solo un proveedor sabe modificar, corre en una única máquina en Campinas y rechazó el 11,4% de las notas de noviembre en el primer intento (1). Proponemos reescribirlo como servicio de Facturación ERP en cuatro meses, por cerca de R$ 310 mil (2), y apagar el antiguo el 30 de junio de 2027.** El resto de este memorando explica por qué parchear cuesta más, qué cambia para quien emite notas y qué puede salir mal.

# Qué tenemos hoy

El emisor recibe de Protheus un archivo de texto por nota, arma el XML, firma con el certificado A1 instalado en la propia máquina y lo envía a la SEFAZ-SP. Cuando la SEFAZ tarda, el programa espera; cuando devuelve tiempo agotado, vuelve a intentar sin saber si el primer intento fue autorizado. Así nacen los rechazos por duplicidad que Fiscal corrige a mano todos los lunes.

Ninguna de estas fallas es exótica. Lo que las vuelve caras es que cada corrección pasa por el proveedor, que cobra por hora y atiende en hasta diez días hábiles (3). El costo que no aparece en la factura es el de Fiscal: en noviembre, 214 cargas salieron de Campinas después del horario acordado por una nota detenida (4).

# Por qué ahora

Tres plazos coinciden en el primer semestre de 2027: la sucursal Recife empieza a facturar en febrero, la nota técnica del IBS y la CBS rige desde abril y el contrato con el proveedor vence en junio (5). Cualquiera de ellos, por sí solo, ya pediría un cambio en el emisor; los tres juntos hacen del parche la opción más cara.

::diagram

# Qué cambia para quien emite

Para quien factura, casi nada en la pantalla. La diferencia aparece cuando algo sale mal: la nota rechazada deja de perderse en un log que solo lee el proveedor y pasa a quedar en Rechazada en el Portal Fiscal, con el código y el texto de la SEFAZ.

Para Fiscal, cambia el lunes. Las duplicidades dejan de existir, porque cada emisión lleva una clave que el servicio consulta antes de reenviar. Las cerca de seis horas por semana que se gastan en corregir notas a mano pasan a la verificación del SPED (6).

# Qué puede salir mal

El mayor riesgo no es técnico. Durante cuatro meses el emisor antiguo y el nuevo conviven, y Fiscal necesita saber, nota por nota, cuál de los dos la emitió. Proponemos que Recife ya empiece en el servicio nuevo y que Campinas migre por serie, comenzando por la serie 2, que solo emite transferencias entre sucursales.

---

# Notas

1. Rechazos en el primer intento, noviembre de 2026: 5.931 de 52.024.
2. Presupuesto detallado en el anexo B; el 62% es personal propio.
3. Tickets con el proveedor en 2026: 23 abiertos, 14 cerrados, mediana de 8 días hábiles.
4. Cargas atrasadas por nota detenida, noviembre de 2026: 214 de 3.106.
5. Contrato de soporte n.º 2019/044, renovado por 12 meses el 30.06.2026.
6. Estimación de Luíza Fernandes de Carvalho, octubre y noviembre de 2026.
