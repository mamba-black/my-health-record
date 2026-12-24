---
schema_version: 9
id: cc-op2b
title: 'Operador: bloquear y desbloquear usuarios'
priority: P1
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

Un empleado despedido sigue con acceso y el dueño no está disponible, o una cuenta está comprometida o abusa del sistema.

## Propuesta

El operador suspende la membresía en una clínica (o la cuenta entera) y puede revertirlo. Las sesiones abiertas se cortan.

## Por decidir

- ¿Se bloquea la membresía en una clínica o la cuenta completa?
- ¿Cómo busca el operador al usuario sin exponer pacientes (correo exacto)?
- ¿Se avisa al dueño y al usuario?

## Reglas comunes

- El operador nunca ve datos de pacientes.
- Toda acción pide un motivo y queda en el registro de auditoría.
- Se parte de `openspec/changes/platform-admin-and-subscriptions`, que hoy deja esto fuera de alcance.

## Avance

Implementado: bloqueo del acceso a una clínica y de la cuenta completa (solo administrador; corta las sesiones), con prueba de punta a punta. Falta: avisos al dueño y al usuario.
