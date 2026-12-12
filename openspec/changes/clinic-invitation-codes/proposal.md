# Proposal

## Why

Hoy un médico o recepcionista que llega por el enlace de una clínica solo puede pedir entrar y esperar la aprobación del dueño o de un administrador. La otra vía, la invitación por correo, exige que la persona ya tenga cuenta y que la acepte después en «Mis clínicas». Cuando la clínica ya decidió sumar a alguien, esa espera sobra: hace falta una invitación que la persona pueda canjear en el mismo momento del alta y entrar directo.

## What Changes

- Nueva **invitación por código** que emite el dueño o un administrador desde el panel del personal. Queda atada a una clínica y a un rol (médico o recepcionista), vence a los 7 días, sirve una sola vez y se puede revocar.
- Cada invitación se entrega de dos formas equivalentes: un **enlace** a partir del enlace de la clínica (hoy `/c/<subdominio>/unirse?codigo=XXXX-XXXX`, y `<subdominio>.<dominio>/unirse?codigo=…` cuando la clínica tenga subdominio propio) y el **código corto** `XXXX-XXXX`, para dictarlo o escribirlo a mano.
- **Canje:** quien tiene sesión canjea el código y recibe la membresía de ese rol sin pasar por la aprobación. Al recepcionista la membresía le queda activa. Al médico le queda pendiente de activación: la regla de colegiatura confirmada no cambia.
- **Alta como médico o recepcionista desde el subdominio de una clínica:** el formulario ofrece escribir el código de invitación, y lo trae ya puesto si la persona llegó por el enlace. Con código, al terminar el alta lo canjea y entra directo. Sin código, sigue el flujo actual: pide entrar y queda pendiente (solicitada) hasta que un dueño o administrador lo acepte.
- **Auditoría:** se registra quién emitió la invitación, cuándo, quién la canjeó o la revocó y cuándo.
- **Protección:** límite de intentos fallidos de canje por usuario. Una clínica de otra red se trata como inexistente, igual que hoy en `RequestMembership`.
- La invitación por correo (`InviteMember`/`JoinClinic`) se mantiene sin cambios.

## Capabilities

### New Capabilities
- `identity/clinic-invitation`: invitaciones de una clínica por enlace y código corto. Cubre emisión, vigencia, uso único, revocación, canje, límite de intentos y auditoría.

### Modified Capabilities
- `identity/role-membership`: el requisito «Ingreso a una clínica existente» suma una tercera vía, el canje de un código de invitación, que admite sin aprobación.
- `identity/signup-intent`: el alta como médico o recepcionista por el enlace de una clínica acepta un código de invitación y, si lo trae, entra directo a la clínica.

## Impact

- **Base de datos:** migración `V11` con la tabla `clinic_invitation` (hash del código, clínica, rol, vencimiento, emisor, canje y revocación) y el registro de intentos fallidos.
- **Backend:** `crates/administration` (dominio de la invitación, repositorio con el Model de toasty y casos de uso para emitir, revocar, listar y canjear), `app_core::domain::access` (acciones protegidas `IssueInvitation` y `RedeemInvitation`) y `bin/clickcare` (handlers gRPC).
- **API (`proto/api.proto`):** RPC `IssueInvitation`, `RevokeInvitation`, `ListInvitations` y `RedeemInvitation`. `SignUpRequest` no cambia: el alta canjea el código justo después, igual que hoy pide entrar.
- **Frontend:** formulario de alta (`SignUpForm.svelte`), nueva ruta `/c/<subdominio>/unirse`, panel del personal (`features/clinic-staff`) para emitir, copiar y revocar invitaciones, y pruebas e2e.
