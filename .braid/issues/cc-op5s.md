---
schema_version: 9
id: cc-op5s
title: 'Operador: acceso temporal de soporte con permiso de la clínica'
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

Algo falla en la agenda o la configuración y la clínica pide ayuda.

## Propuesta

El dueño concede un acceso con caducidad a la configuración y agenda, sin datos clínicos; puede revocarlo.

## Por decidir

- ¿Qué pantallas ve y si puede editar o solo mirar.
- ¿La agenda muestra nombres de pacientes? Habría que ocultarlos.
- Revisar con asesoría legal (Ley 29733).

## Reglas comunes

- El operador nunca ve datos de pacientes.
- Toda acción pide un motivo y queda en el registro de auditoría.
- Se parte de `openspec/changes/platform-admin-and-subscriptions`, que hoy deja esto fuera de alcance.

## Avance

Implementado en `claude/keen-cannon-srkzgq`, **sin pruebas ejecutadas** (solo compila):

- Dos roles de operador: `ADMIN` (todo) y `SUPPORT` (`clickcare operator add --support <correo>`). Soporte no puede suspender ni reactivar, cambiar dominio, nombre o dueño, ni tocar planes y pagos.
- Botón del dueño en «Mis clínicas»: 1 hora o 1 día, con motivo, y puede quitarlo. Sirve a cualquier operador.
- Código por teléfono: llega al correo del dueño, vence en 15 minutos, 5 intentos, abre 1 hora solo para quien lo pidió. Necesita `SMTP_HOST`.
- El operador ve horarios y citas de 14 días, sin pacientes, solo lectura. Todo queda en el historial.

Falta: pruebas, y la revisión legal (Ley 29733) antes de activarlo.
