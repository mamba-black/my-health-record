# Tasks

Orden de implementación acordado: grupos 1 y 2; clínicas, planes y pagos del grupo 5 (5.1, 5.2 y 5.4); panel `/admin` (6.1 y 6.2); y al final las restricciones y límites (3 y 4) con el resto de 5, 6 y 7. Así el operador puede ver las clínicas y registrar pagos antes de que algo se bloquee.

## 1. Esquema y dominio de la suscripción

- [x] 1.1 Crear los crates `subscription` y `platform` en el workspace, con su `AGENTS.md`, y agregarlos al mapa de `AGENTS.md` raíz y de `backend/AGENTS.md`. Verificar con `cargo check --workspace`
- [x] 1.2 Crear la migración (siguiente número libre) con los esquemas `platform` y `subscription`, las columnas de suspensión, el trigger de auditoría, la función `consume_appointment`, el trigger de suscripción por red y el relleno de redes existentes; reflejarla en el DBML. Verificar contra Postgres que toda red, incluidas las que no tienen dueño, tiene una suscripción con 90 días
- [x] 1.3 Implementar `Plan` (capacidades, límites, `is_assignable`) y la función pura `stage`. Verificar con pruebas de los días 0, 1, 15, 16, 60 y 61, el cambio de día en Lima y el plan Gratis
- [x] 1.4 Implementar el agregado de pago (registro, anulación, cobertura recalculada) y sus repositorios con el Model de toasty. Verificar con pruebas de referencia duplicada, anulación y periodo inválido contra Postgres

## 2. Operador y auditoría

- [x] 2.1 Implementar operadores, TOTP cifrado, bloqueo por intentos y los comandos `operator add`, `disable` y `reset-totp`. Verificar con pruebas de código reutilizado, cinco fallos y secreto ilegible en la base
- [x] 2.2 Implementar la sesión de operador con clave y `typ` propios y su comprobación en cada llamada, y publicar `PlatformAuthApi.SignIn`. Verificar que un token de operador se rechaza en las APIs de clínica, uno de clínica en las de plataforma y uno de operador desactivado en cualquiera
- [x] 2.3 Implementar `AuditLog` transaccional, con la función SQL `platform.record_audit` que cada contexto llama en su propia transacción, y su consulta con filtros (`PlatformAdminApi.ListAuditEvents`). Verificar contra Postgres que `UPDATE`, `DELETE` y `TRUNCATE` fallan y que un fallo de auditoría revierte el cambio
- [x] 2.4 Documentar en `backend/AGENTS.md` y `.env.example` las variables `PLATFORM_*` y el alta del primer operador. Verificar ejecutando los comandos documentados en local

## 3. Autorización por suscripción

- [ ] 3.1 Dividir `ManageAppointment` en `CancelAppointment` y `RescheduleAppointment`, y agregar `ExportClinicData` y `ViewSubscription`. Verificar que las pruebas existentes de `authorize` y `scheduling` pasan
- [ ] 3.2 Agregar `SubscriptionView` y la matriz acción × etapa a `authorize`, con los rechazos nuevos. Verificar con un `#[case]` por acción y etapa, y con suscripción ausente
- [ ] 3.3 Cargar la suscripción de la red en todos los llamadores (`administration`, `scheduling`, `patient_api_impl`, `clinic_api_impl`), en `CreateClinic` y al reprogramar el paciente. Verificar con pruebas de uso de los escenarios de solo lectura y de baja, y que pagar tras la baja recupera el acceso en la siguiente petición
- [ ] 3.4 Mapear los rechazos a gRPC ocultando plan y etapa a quien no es dueño, y agregar `SUBSCRIPTION_ENFORCEMENT`, con un comando que renueva a 90 días desde la activación la cortesía de las redes en plan pagado sin pagos vigentes. Verificar con pruebas de cada mapeo, de que `observe` registra sin rechazar y de que el comando no toca redes con pagos
- [ ] 3.5 Actualizar la matriz en `backend/AGENTS.md`. Verificar que coincide con las pruebas

## 4. Límites

- [ ] 4.1 Consumir el tope de citas en la transacción de reserva propia, reserva de recepción y sobrecupo. Verificar contra Postgres con dos reservas simultáneas en 49 de 50, y que reprogramar no consume
- [ ] 4.2 Aplicar el tope de médicos en cada transición a `ACTIVE`. Verificar con activaciones simultáneas, un médico en dos clínicas y una reducción por debajo del uso
- [ ] 4.3 Ocultar los cupos públicos en solo lectura, de baja o con el tope alcanzado, sin mencionar pagos. Verificar con pruebas de `PublicSchedulingApi` y que `FindClinicByDomain` sigue respondiendo

## 5. Casos de uso y API

- [x] 5.1 Implementar en `platform` listar, ver detalle con totales, suspender, reactivar y gestionar el dominio, con motivo y auditoría. Verificar con pruebas de reactivar una clínica pendiente, dominio ocupado y falta de motivo
- [x] 5.2 Implementar cambio de plan (al pasar de Gratis a un plan pagado, fijar la cortesía en el día anterior), registro y anulación de pagos con auditoría. Verificar que una red de baja vuelve a estar al día al pagar y que el plan Clínica se rechaza
- [ ] 5.3 Implementar la exportación del dueño. Verificar que el ZIP contiene solo la clínica pedida, funciona de baja y suspendida, y queda auditada
- [x] 5.4 Completar `PlatformAdminApi` (creada en el grupo 2 junto con `PlatformAuthApi`) en `proto/api.proto`, con sus handlers y la lista de hosts permitidos (`PLATFORM_ALLOWED_HOSTS`). Verificar con pruebas de integración y revisar que ningún mensaje de plataforma tiene campos de pacientes
- [ ] 5.5 Implementar el worker de avisos. Verificar con reloj simulado los seis avisos, un reinicio y un pago anticipado
- [ ] 5.6 Agregar `SubscriptionApi` a `proto/api.proto`, para que el dueño vea su plan, etapa y consumo. Verificar que un recepcionista recibe «permiso denegado» y que ningún mensaje tiene campos de pacientes
- [ ] 5.7 Actualizar `backend/docs/use_cases.md`. Verificar que cubre operación, pagos, etapas y exportación

## 6. Frontend

- [x] 6.1 Regenerar el cliente gRPC y crear `/admin` con ingreso por Google y TOTP y sesión en memoria. Verificar con `bun run check` y una prueba e2e de ingreso, rechazo y sesión vencida. El panel pide la API a su propio host (el de `PLATFORM_ALLOWED_HOSTS`), no a uno común con las clínicas.
- [x] 6.2 Crear el listado y el detalle de clínicas con suspensión, dominio, plan, pagos y auditoría. Verificar con una prueba e2e de registrar un pago y suspender con motivo
- [ ] 6.3 Crear la página de suscripción del dueño con uso, exportación e instrucciones de pago, y llevarlo allí si su red está de baja. Verificar con una prueba e2e
- [ ] 6.4 Mostrar los avisos de etapa y deshabilitar las acciones restringidas según el rol. Verificar con pruebas e2e de gracia, solo lectura y baja como dueño, recepcionista y paciente
- [ ] 6.5 Actualizar `frontendts/docs/use_cases.md`. Verificar que describe los flujos del operador y del dueño

## 7. Integración

- [ ] 7.1 Recorrer de punta a punta el ciclo completo con reloj simulado (Gratis → Agenda → gracia → solo lectura → baja → pago) y verificar que no se pierde ningún dato
- [ ] 7.2 Correr `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `bun run check` y `bun run test:e2e`, y verificar que todo pasa
