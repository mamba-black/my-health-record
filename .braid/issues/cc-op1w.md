---
schema_version: 9
id: cc-op1w
title: 'Operador: transferir la propiedad de una clínica'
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

El dueño pierde su cuenta de Google o su correo, fallece, o la clínica se vende o los socios se separan. Hoy nadie puede cambiar al dueño.

## Propuesta

El operador invita al nuevo dueño o transfiere la propiedad, previa verificación del representante. El anterior pierde el rol al aceptar el nuevo.

## Por decidir

- ¿Qué prueba se exige (documento, RUC, confirmación del dueño anterior)?
- ¿Se pide la confirmación de un segundo operador?
- La red (`clinical_network`) es del dueño: ¿qué pasa si tiene varias clínicas?

## Reglas comunes

- El operador nunca ve datos de pacientes.
- Toda acción pide un motivo y queda en el registro de auditoría.
- Se parte de `openspec/changes/platform-admin-and-subscriptions`, que hoy deja esto fuera de alcance.

## Avance

Implementado: el operador cambia el dueño desde el panel por una cuenta de la red, con prueba de punta a punta. Falta: definir qué prueba de representación se exige.
