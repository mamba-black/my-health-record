# Tasks

## 1. Esquema y dependencias

- [ ] 1.1 Crear `backend/migrations/V11__invitaciones.sql` con `clinic_invitation` (índice por `organization_id`, `code_hash` único) e `invitation_redeem_failure` (índice `(user_id, failed_at)`), y reflejarlo en el DBML de `backend/ddl/`. Verificar que el backend arranca y aplica `V11` en el Postgres local (podman `e2e-pg`)
- [ ] 1.2 Agregar `sha2` y `rand` (con `OsRng`) a las dependencias del workspace usadas por `crates/administration`. Verificar con `cargo check --workspace`

## 2. Dominio de la invitación

- [ ] 2.1 Crear en `crates/administration/src/domain` el agregado `Invitation`: id UUIDv7, clínica, rol, `code_hash`, vencimiento, emisión, canje y revocación, con estado derivado (vigente, canjeada, vencida o revocada) y constructor que rechaza los roles dueño y administrador. Verificar con pruebas unitarias del estado derivado y del rechazo de roles
- [ ] 2.2 Implementar la generación del código (8 caracteres del alfabeto `ABCDEFGHJKLMNPQRSTUVWXYZ23456789`, formato `XXXX-XXXX`), la normalización (mayúsculas, sin guiones ni espacios) y el resumen SHA-256. Verificar con pruebas de que `k7m2qx9p`, `K7M2-QX9P` y `k7m2 qx9p` dan el mismo resumen y de que el código generado no contiene `0`, `O`, `1` ni `I`
- [ ] 2.3 Agregar `ProtectedAction::IssueInvitation` (dueño o administrador activo) y `ProtectedAction::RedeemInvitation` (nombres, apellido paterno, teléfono y documento, como `RequestMembership`) en `app_core::domain::access`. Verificar con pruebas de `authorize` para dueño, administrador, médico y un usuario sin datos

## 3. Persistencia

- [ ] 3.1 Crear `InvitationRecord` con el Model de toasty y su repositorio (`insert`, `find_by_code_hash`, `list_by_organization`, `revoke`, `mark_redeemed` condicional que devuelve si actualizó) y registrarlo en `build_state`. Verificar con una prueba de repositorio contra el Postgres local
- [ ] 3.2 Crear el repositorio de intentos fallidos (`count_recent(user_id, desde)`, `record(user_id)` que además borra los fallos de más de un día). Verificar con una prueba de repositorio

## 4. Casos de uso

- [ ] 4.1 Implementar `issue_invitation`, `list_invitations` y `revoke_invitation` en `MembershipUseCase` (o en un `InvitationUseCase` hermano), con `authorize(IssueInvitation)`, una clínica de otra red tratada como inexistente y revocar solo si está vigente. Verificar con pruebas de uso: el dueño emite, el médico recibe «permiso denegado», no se puede emitir como dueño y revocar dos veces falla
- [ ] 4.2 Implementar `redeem_invitation` en una transacción según el diseño (límite de intentos, búsqueda por resumen, error único «El código no es válido o ya no está vigente», `authorize(RedeemInvitation)`, REQUESTED o INVITED que pasa a `status_after_admission`, `AlreadyExists` para otros estados y `mark_redeemed` condicional). Verificar con pruebas de uso de cada escenario de `specs/identity/clinic-invitation`: médico queda PENDING, recepcionista ACTIVE, segundo canje, vencido, revocado, otra red, ya tiene el rol, solicitud previa que se actualiza, faltan datos sin consumir la invitación, y 5 fallos que bloquean
- [ ] 4.3 Agregar una prueba de concurrencia: dos canjes simultáneos del mismo código y solo uno gana. Verificar con `cargo test -p administration`

## 5. API gRPC

- [ ] 5.1 Agregar a `proto/api.proto` (y a la copia de `backend/proto` si aplica) los mensajes `Invitation`, `IssuedInvitation`, `Invitations`, `IssueInvitationRequest`, `InvitationIdRequest` y `RedeemInvitationRequest`, el enum `InvitationStatus` y los RPC `IssueInvitation`, `ListInvitations`, `RevokeInvitation` y `RedeemInvitation`. Verificar con `cargo build -p clickcare`
- [ ] 5.2 Implementar los handlers en `bin/clickcare` con el mapeo de errores (`NotFound`, `AlreadyExists`, `PermissionDenied`, `ResourceExhausted` y faltan datos → ventana «Completa tus datos»), sin registrar el código en los logs. Verificar con `cargo clippy --workspace --all-targets -- -D warnings` y `cargo test --workspace`
- [ ] 5.3 Documentar las invitaciones por código en `backend/docs/use_cases.md` y en `backend/crates/administration/AGENTS.md`. Verificar que mencionan emisión, canje, vigencia y límite de intentos

## 6. Frontend

- [ ] 6.1 Regenerar el cliente gRPC (`src/shared/api/grpc/generated`) y agregar `issueInvitation`, `listInvitations`, `revokeInvitation` y `redeemInvitation` a `shared/api/clinic/clinic-api.ts`, más la función que arma el enlace de invitación a partir del enlace de la clínica. Verificar con `bun run check`
- [ ] 6.2 Crear la ruta `/c/[subdomain]/unirse` que recuerda la clínica y el código y redirige a `/my-clinics?canjear=<código>` con sesión o al alta sin sesión. Verificar con una prueba e2e de los dos caminos
- [ ] 6.3 En `SignUpForm.svelte`, agregar «Código de invitación (opcional)» para médico en «Unirme a una clínica» y para recepcionista, ya lleno con el código recordado, y redirigir a `?canjear=` con código o a `?solicitar=` sin él. Verificar con `bun run check` y una prueba e2e del alta con código
- [ ] 6.4 En `/my-clinics`, manejar `?canjear=`: canjear, mostrar la clínica a la que entró y, si el código falla, mostrar el mensaje y ofrecer `RequestMembershipForm` con la clínica recordada. Verificar con una prueba e2e del código vencido o inválido
- [ ] 6.5 En `StaffPanel.svelte`, agregar la sección «Invitaciones»: «Invitar con código» con selector de rol, código y enlace con botones de copiar (una sola vez), y lista con estado, emisor, quien canjeó o revocó, y «Revocar». Verificar con una prueba e2e: el dueño emite, otra cuenta canjea y el panel muestra la invitación canjeada
- [ ] 6.6 Actualizar `frontendts/docs/use_cases.md` con los flujos de invitación por código. Verificar que describe emitir, compartir, canjear en el alta y canjear desde «Mis clínicas»

## 7. Integración

- [ ] 7.1 Correr la batería completa (`cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`, `bun run check` y `bun run test:e2e` contra el Postgres local en podman) y verificar que todo pasa
- [ ] 7.2 Validar el cambio con `openspec validate clinic-invitation-codes` y verificar que no hay errores
