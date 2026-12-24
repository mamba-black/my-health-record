# Proposal

## Why

ClickCare es un negocio, pero hoy no puede cobrar ni operar a sus clientes: no existe un rol de operador de la plataforma, nadie puede suspender una clínica desde el sistema y no hay planes, límites ni consecuencias por impago. Hace falta antes de tener clínicas pagando, y sin que cobrar o dar soporte ponga en riesgo la atención ni la privacidad de los pacientes.

## What Changes

- **Operador de la plataforma:** identidad propia, separada de las cuentas de las clínicas, con segundo factor y sesión corta. Administra clínicas y suscripciones, y no accede a datos de pacientes.
- **Panel de administración:** listar redes y clínicas con sus datos administrativos y totales, suspender y reactivar una clínica, y gestionar su dominio propio.
- **Auditoría:** cada consulta y cambio de un operador queda registrado y no se puede modificar.
- **Planes por red clínica:** Gratis, Agenda y Clínica, definidos por capacidades y límites. Se cobra por médico activo. El plan Clínica queda definido, pero no se puede asignar hasta que exista la historia clínica.
- **Pagos manuales:** el operador registra cada pago (transferencia, Yape u otro) y el periodo que cubre.
- **Etapas de impago:** al día → en gracia (días 1 a 15) → solo lectura (16 a 60) → de baja (desde el 61). Registrar un pago que cubra la fecha actual devuelve el servicio con todos los datos. Ninguna etapa borra información.
- **Exportación:** el dueño puede exportar los datos de sus clínicas en cualquier etapa.
- **BREAKING:** crear citas, pacientes, clínicas o activar médicos puede rechazarse por la etapa o el límite del plan. Las redes existentes reciben 90 días de transición en el plan Agenda.

**Fuera de alcance:** pasarela y cobro automático, comprobantes electrónicos (SUNAT), acceso temporal de soporte a la agenda o configuración de una clínica, cambio de dueño, cierre voluntario de clínicas (`cc-e9mv`) y aplicación del límite de historias (el contexto `clinical` aún no existe).

> **Validación legal pendiente**: Ley N° 29733 (datos personales), Ley N° 30024 y NTS N° 139-MINSA (conservación y entrega de la historia clínica). Revisar junto con `my-health-record-pvo`: la restricción por impago, el plazo de conservación y el contrato con las clínicas.

## Capabilities

### New Capabilities
- `platform/operator-access`: identidad, ingreso con segundo factor y sesión de los operadores, y su separación de las cuentas de clínicas.
- `platform/clinic-administration`: consulta administrativa, suspensión, reactivación y dominio de las clínicas.
- `platform/audit-trail`: registro inalterable de lo que hace cada operador.
- `subscription/plans-and-limits`: planes por red, capacidades, límites y su aplicación.
- `subscription/payment-lifecycle`: pagos manuales, etapas de impago, recuperación, avisos y exportación.

### Modified Capabilities
- `access-control/action-authorization`: la autorización suma la suscripción de la red (etapa y capacidades) como cuarta condición, con rechazos propios.

## Impact

- **Base de datos:** migración con el siguiente número libre (hoy `V14`): esquemas `platform` y `subscription`, y columnas de suspensión en `administration.organization`.
- **Backend:** crates nuevos `platform` y `subscription`; cambios en `core` (`authorize`), `administration`, `scheduling` y `bin/clickcare`. `billing` no cambia: es lo que la clínica cobra a sus pacientes.
- **API (`proto/api.proto`):** servicios nuevos `PlatformAuthApi`, `PlatformAdminApi` y `SubscriptionApi`.
- **Frontend:** área `/admin` para operadores, página de suscripción del dueño y avisos de etapa.
- **Cambios en curso:** `clinic-invitation-codes` agrega otra vía para activar médicos y deberá respetar el límite. Además, sus tareas piden la migración `V12`, número que ya está ocupado.
