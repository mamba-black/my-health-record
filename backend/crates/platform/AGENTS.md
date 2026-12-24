# Operación de la Plataforma Bounded Context (`crates/platform`)

* **Responsabilidad**: identidad de los operadores de ClickCare, administración de clínicas como clientes (consulta, suspensión, dominio) y auditoría de lo que hace cada operador.
* **Recursos FHIR**: ninguno. No es un contexto clínico ni sustituye al `AuditEvent` de `crates/legal_archive`.
* **Esquema**: `platform` (`operator`, `audit_event`), creado en V14; función `platform.record_audit` en V15.
* **Estado**: ✅ operadores, ingreso, auditoría y administración de clínicas. Panel: `/admin` en `frontendts`. Diseño en [`openspec/changes/platform-admin-and-subscriptions`](../../../openspec/changes/platform-admin-and-subscriptions/design.md).

## Reglas de Dominio

* **El operador no es un usuario**: no vive en `identity.user_account` ni pertenece a una red, y nunca obtiene membresías.
* **Sin datos de pacientes**: ninguna operación los lee ni los modifica; la actividad se muestra solo como totales.
* **Auditoría de solo inserción**: `platform.audit_event` rechaza `UPDATE`, `DELETE` y `TRUNCATE`. Cada cambio se guarda en la misma transacción que su evento, con `platform.record_audit`; las consultas se registran antes de responder.
* **Ingreso**: cuenta de Google con correo verificado (la primera queda fijada por su `sub`) más un código TOTP de un solo uso. El intento se cuenta antes de verificar el código; cinco fallos en 15 minutos bloquean 15 minutos. Todo rechazo responde lo mismo; el motivo solo va al log.
* **Sesión**: 30 minutos, sin renovación, con clave y `typ` propios. Cada llamada comprueba en la base que el operador siga activo.
* **Alta y baja solo por comando**: `clickcare operator add | disable | reset-totp <correo>`. El enlace de enrolamiento se muestra una vez y nunca va al log.
* **Clínicas**: el puerto `ClinicAdministration` (adaptador en `bin/clickcare/src/infrastructure/platform.rs`) entrega datos de la clínica, su dueño y totales. Suspender, reactivar y cambiar el dominio exigen motivo y fallan si la clínica cambió desde que se leyó.
* **Sin dependencias entre contextos**: lo que necesita de `administration` y `subscription` entra por puertos que conecta `bin/clickcare`.
