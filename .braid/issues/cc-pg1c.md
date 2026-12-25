---
schema_version: 9
id: cc-pg1c
title: Cobro automático de la suscripción con una pasarela de pago
priority: P2
status: open
type: design
deps: []
tags:
- platform
- subscription
owner: null
created_at: 2026-12-25T22:55:00Z
---

## Caso de uso

El dueño paga su plan en línea y la cobertura de la red se actualiza sola, sin que un operador lo registre a mano.

## Hoy

El dueño sube su comprobante y el operador lo verifica, o el operador registra el pago por el monto acordado. El cambio de plan lo pide el dueño en «Mi pago» y lo aprueba un operador.

## Por decidir

- Precio por médico: no está fijado.
- Pasarela: se mencionó Culqi, sin elegirla todavía.
- ¿Cobro recurrente con tarjeta o un pago por mes?
- Si el cobro es automático, ¿el cambio de plan sigue necesitando aprobación?
- Comprobante que se emite al cobrar (boleta o factura electrónica).

## Reglas

- Las claves de la pasarela no van en el repositorio ni en el chat.
- Cada pago y cada cambio queda en el registro de auditoría.
