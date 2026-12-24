---
schema_version: 9
id: cc-op3c
title: 'Operador: crear o invitar usuarios de una clínica'
priority: P2
status: open
type: design
deps: []
tags:
- platform
- administration
owner: null
created_at: 2026-12-24T14:14:04Z
---

## Caso de uso

Una clínica nueva o sin dueño activo necesita dar de alta a su dueño o a su personal.

## Propuesta

El operador envía una invitación por correo; la persona entra con su Google. No se crean cuentas ni contraseñas a mano. Reusar `clinic-invitation-codes`.

## Por decidir

- ¿Solo invita dueños, o también médicos y recepción?
- ¿Cuánto dura la invitación?

## Reglas comunes

- El operador nunca ve datos de pacientes.
- Toda acción pide un motivo y queda en el registro de auditoría.
- Se parte de `openspec/changes/platform-admin-and-subscriptions`, que hoy deja esto fuera de alcance.

## Avance

Implementado: invitar como personal una cuenta ya registrada en la red. Falta: pruebas e invitar a quien no tiene cuenta.
