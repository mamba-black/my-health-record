# Design

## Context

- `MembershipUseCase` (`crates/administration/src/application/membership_usecase.rs`) ya tiene las otras dos vías de ingreso. `invite` + `join` es la invitación por correo, que crea la membresía INVITED y luego la acepta. `request_membership` + `approve` crea la membresía REQUESTED y luego la aprueba. Las dos terminan en `status_after_admission(role)`, que deja ACTIVE al recepcionista y PENDING al médico.
- `request_membership` resuelve la clínica por subdominio con `find_organization_and_network_by_subdomain` y trata como inexistente una clínica de otra red (`ctx.network_id`).
- Las acciones protegidas viven en `app_core::domain::access` (`ProtectedAction`, `authorize`). Cuando faltan datos de perfil, el frontend muestra la ventana «Completa tus datos».
- El alta (`SignUpForm.svelte`) no pide entrar en el mismo RPC: redirige a `/my-clinics?solicitar=<sub>&rol=…`, y esa página llama a `RequestMembership` con la sesión ya abierta.
- La persistencia usa el Model de toasty (ver el commit `f2da978`). Las fechas son `TIMESTAMPTZ` y los identificadores UUIDv7.

## Goals / Non-Goals

**Goals:**
- Una cuarta pieza del ciclo de membresía: emitir, listar, revocar y canjear invitaciones, reutilizando `status_after_admission` para que el canje no invente estados nuevos.
- Que el alta con código use el mismo patrón de redirección que el alta sin código.

**Non-Goals:**
- Enviar la invitación por correo, SMS o WhatsApp desde el sistema. El dueño copia el enlace y lo comparte por su cuenta.
- Invitaciones de varios usos o un código fijo por clínica.
- Invitar como dueño o administrador por código. Para administrador sigue la invitación por correo.
- Cambiar `SignUpRequest`.

## Decisions

### 1. Tabla propia `clinic_invitation`, no una membresía INVITED
La invitación existe antes de saber quién la canjeará, así que no puede ser una fila de `membership`, que exige `user_id`. La migración `V11__invitaciones.sql` crea:

```
clinic_invitation(
  id uuid pk,                     -- UUIDv7
  organization_id uuid not null references organization,
  role text not null,             -- PRACTITIONER | RECEPTIONIST
  code_hash text not null unique, -- SHA-256 en hex del código normalizado
  expires_at timestamptz not null,
  issued_by uuid not null, issued_at timestamptz not null,
  redeemed_by uuid null, redeemed_at timestamptz null,
  revoked_by uuid null, revoked_at timestamptz null
)
index (organization_id)
```

El estado (vigente, canjeada, vencida o revocada) se deriva de esas columnas, sin guardar una columna de estado que pueda desincronizarse.

### 2. Código: 8 caracteres de un alfabeto de 32, resumen SHA-256 sin sal
- El alfabeto es `ABCDEFGHJKLMNPQRSTUVWXYZ23456789`, sin `0`, `O`, `1` ni `I`. Da 32⁸ ≈ 1,1·10¹² combinaciones. El código se genera con `rand::rngs::OsRng`.
- Antes del resumen se normaliza: se pasa a mayúsculas y se quitan guiones y espacios.
- Se usa SHA-256 y no argon2 porque el canje busca por el resumen (`where code_hash = $1`) sin conocer la clínica. Un resumen con sal obligaría a recorrer todas las invitaciones. La entropía del código, el vencimiento a 7 días, el uso único y el límite de intentos bastan contra la fuerza bruta.
- Alternativa descartada: un token largo solo en el enlace. No se puede dictar, que era un requisito.

### 3. Canje atómico
`redeem` hace, en una transacción:
1. Comprueba el límite de intentos (decisión 4).
2. Busca la invitación por `code_hash`. Si no existe, o la clínica es de otra red, o está canjeada, vencida o revocada, falla con el mismo `NotFound("El código no es válido o ya no está vigente")` y registra el fallo.
3. Aplica `authorize(ProtectedAction::RedeemInvitation, …)`, con los mismos datos de perfil que `RequestMembership`. Si faltan datos, devuelve la ventana «Completa tus datos» y no cuenta como fallo.
4. Busca una membresía existente del mismo rol. Si está REQUESTED o INVITED, la actualiza con `status_after_admission`. Si está en otro estado, falla con `AlreadyExists`. Si no existe, inserta una nueva con `status_after_admission`.
5. Marca la invitación como canjeada con `update … set redeemed_by, redeemed_at where id = $1 and redeemed_at is null and revoked_at is null and expires_at > now()`. Si no actualiza ninguna fila, otro canje ganó la carrera y la transacción se deshace.

Los errores de los pasos 3 y 4 no consumen la invitación, porque la transacción se deshace.

### 4. Límite de intentos en la base, no en memoria
Se usa la tabla `invitation_redeem_failure(user_id uuid, failed_at timestamptz)` con índice `(user_id, failed_at)`. Antes de canjear se cuentan los fallos de los últimos 15 minutos y, desde 5, se responde `ResourceExhausted("Demasiados intentos. Espera unos minutos.")`. Cada escritura borra los fallos de ese usuario con más de un día. Se descartó un contador en memoria: el servidor puede tener varias réplicas y se pierde al reiniciar.

### 5. Acciones protegidas y API
- `ProtectedAction::IssueInvitation` es para dueño o administrador activo de la clínica. La usan emitir, listar y revocar.
- `ProtectedAction::RedeemInvitation` es para un usuario con sesión, con nombres, apellido paterno, teléfono y documento.
- Los RPC nuevos van en el servicio de administración de `proto/api.proto`:
  - `IssueInvitation(IssueInvitationRequest{organization_id, role}) → IssuedInvitation{invitation, code}`
  - `ListInvitations(ClinicIdRequest) → Invitations`
  - `RevokeInvitation(InvitationIdRequest) → Invitation`
  - `RedeemInvitation(RedeemInvitationRequest{code}) → Membership`
- `Invitation` lleva id, rol, estado derivado, fechas y el nombre visible del emisor, de quien la canjeó y de quien la revocó. Nunca lleva el código.
- El enlace lo arma el frontend: el enlace de la clínica (hoy `/c/<subdominio>` sobre el origen actual) más `/unirse?codigo=<código>`. El backend no tiene configurado un dominio base, y así, cuando lleguen los subdominios propios (`subdomain-multitenancy-network-isolation`), solo cambia la función que arma el enlace de la clínica.

### 6. Frontend
- Nueva ruta `/c/[subdomain]/unirse?codigo=…`. Recuerda la clínica y guarda el código igual que `rememberedClinicLink()` guarda la clínica. Con sesión, redirige a `/my-clinics?canjear=<código>`. Sin sesión, redirige al alta.
- En `SignUpForm.svelte`, cuando la persona es médico en modo «Unirme a una clínica», o recepcionista, aparece el campo «Código de invitación (opcional)», ya lleno si hay uno guardado. Con código, el alta redirige a `/my-clinics?canjear=<código>`. Sin código, mantiene `?solicitar=`.
- En `/my-clinics`, `?canjear=` llama a `RedeemInvitation`. Si falla por código inválido, muestra el mensaje y ofrece `RequestMembershipForm` con la clínica del subdominio.
- En `features/clinic-staff/StaffPanel.svelte` se agrega la sección «Invitaciones» con el botón «Invitar con código». Elige el rol, muestra el código y el enlace con botones de copiar (una sola vez), y lista las invitaciones con su estado y la acción «Revocar».

## Risks / Trade-offs

- [El código se filtra a un tercero (un chat grupal)] → Es de uso único y vence a 7 días. El dueño puede revocarlo y ve quién lo canjeó. Y el médico que entra igual necesita la colegiatura confirmada para atender.
- [Fuerza bruta repartida entre muchas cuentas] → Cada cuenta tiene 5 intentos cada 15 minutos. Con 1,1·10¹² combinaciones y pocas invitaciones vigentes, la probabilidad sigue siendo despreciable. Si hiciera falta, se puede agregar un límite por IP.
- [Resumen sin sal] → Aceptado: el código es aleatorio y de vida corta, no una contraseña elegida por una persona.
- [El dueño pierde el código antes de compartirlo] → Lo revoca y emite otro. No se puede volver a mostrar a propósito.

## Migration Plan

`V11__invitaciones.sql` solo agrega tablas, no toca datos existentes. Se aplica con refinery al arrancar el backend, como `V9`. Para deshacerlo basta borrar las dos tablas y volver a la versión anterior del binario: ninguna otra tabla depende de ellas.
