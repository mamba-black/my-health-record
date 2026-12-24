# Spec Delta

## MODIFIED Requirements

### Requirement: Autorización por membresía, datos y estado de la clínica
El servidor SHALL autorizar cada acción protegida solo si se cumplen a la vez cuatro condiciones, evaluadas en este orden: el rol y el estado de la membresía, el estado de la clínica, la suscripción de su red (ver `subscription/payment-lifecycle` y `subscription/plans-and-limits`) y los datos que exige la acción (ver `identity/progressive-profiling`). La matriz completa está en `design.md`.

#### Scenario: Las tres condiciones
- **WHEN** un médico con membresía activa y colegiatura confirmada registra una atención en una clínica activa cuya red está al día y tiene un plan que incluye historia clínica
- **THEN** el servidor autoriza la acción

#### Scenario: Suscripción desconocida
- **WHEN** no se puede determinar la suscripción de la red de una clínica
- **THEN** el servidor rechaza la acción que depende de ella

## ADDED Requirements

### Requirement: Rechazo por suscripción
Cuando la etapa, el plan o un límite impiden una acción, el servidor SHALL responder con un error propio, distinto de «permiso denegado», de «clínica no activa» y de «datos faltantes». El detalle del plan SHALL revelarse solo al dueño.

#### Scenario: Recepcionista en solo lectura
- **WHEN** un recepcionista intenta registrar un paciente en una red en solo lectura
- **THEN** el servidor indica que el servicio está restringido y que consulte al dueño

#### Scenario: Sin permiso no se revela la suscripción
- **WHEN** un usuario sin membresía intenta registrar un paciente en una red en solo lectura
- **THEN** el servidor responde «permiso denegado» sin mencionar la restricción

### Requirement: Suscripción de la red de la clínica
La suscripción evaluada SHALL ser la de la red a la que pertenece la clínica donde se actúa. Al crear una clínica SHALL evaluarse la de la red del dueño, si ya tiene una.

#### Scenario: Crear otra clínica en solo lectura
- **WHEN** un dueño cuya red está en solo lectura intenta crear otra clínica
- **THEN** el servidor la rechaza por suscripción

#### Scenario: Primera clínica
- **WHEN** un usuario sin red propia crea su primera clínica
- **THEN** el servidor la autoriza si tiene sus nombres registrados
