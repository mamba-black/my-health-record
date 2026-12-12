# Spec Delta

## Purpose

Permite que una clínica sume personal sin pasar por la aprobación: el dueño o un administrador emite una invitación de un solo uso, que se entrega como enlace o como código corto, y quien la canjea entra directo con el rol indicado.

## ADDED Requirements

### Requirement: Emisión de invitaciones
Un dueño o administrador de una clínica SHALL poder emitir una invitación para esa clínica con el rol médico o recepcionista, y nadie más SHALL poder hacerlo. La invitación SHALL NOT poder emitirse con el rol de dueño ni de administrador. La invitación SHALL vencer 7 días después de emitida. Quien emite SHALL ver en ese momento el código y el enlace de invitación, que es el enlace de la clínica seguido de `/unirse?codigo=XXXX-XXXX`.

#### Scenario: Dueño emite una invitación de médico
- **WHEN** el dueño emite una invitación de médico para su clínica `san-borja`
- **THEN** recibe un código como `K7M2-QX9P` y el enlace `/c/san-borja/unirse?codigo=K7M2-QX9P`, con vencimiento a 7 días

#### Scenario: Médico intenta emitir una invitación
- **WHEN** un médico activo de la clínica intenta emitir una invitación
- **THEN** el servidor responde «permiso denegado»

#### Scenario: Invitación de dueño
- **WHEN** un administrador intenta emitir una invitación con el rol de dueño
- **THEN** el servidor la rechaza indicando que solo se invita como médico o recepcionista

#### Scenario: Clínica de otra red
- **WHEN** el dueño de una clínica intenta emitir una invitación para una clínica de otra red
- **THEN** el servidor responde que la clínica no existe

### Requirement: Formato del código
El código SHALL tener 8 caracteres, mostrados como `XXXX-XXXX`, de un alfabeto sin caracteres ambiguos (sin `0`, `O`, `1` ni `I`).

#### Scenario: Código legible
- **WHEN** se emite una invitación
- **THEN** su código tiene la forma `XXXX-XXXX` y no contiene `0`, `O`, `1` ni `I`

### Requirement: El código no se guarda en claro
El sistema SHALL guardar solo un resumen criptográfico del código, nunca el código en claro. Después de emitida, una invitación SHALL NOT poder volver a mostrar su código. Si se pierde, se revoca y se emite otra.

#### Scenario: Listado sin códigos
- **WHEN** el dueño lista las invitaciones de su clínica
- **THEN** ve el rol, el estado, quién la emitió y las fechas de cada invitación, pero no su código

### Requirement: Canje de una invitación
Un usuario con sesión SHALL poder canjear un código vigente de una clínica de su red. Al canjearlo, el sistema SHALL crearle la membresía con el rol de la invitación, sin pasar por la aprobación: activa si es recepcionista, y pendiente de activación si es médico (ver `identity/role-membership`). El canje SHALL aceptar el código con o sin guion y sin distinguir mayúsculas de minúsculas. Canjear SHALL exigir los mismos datos que pedir entrar: nombres, apellido paterno, teléfono y documento.

#### Scenario: Médico canjea el código
- **WHEN** un médico canjea un código vigente de médico de `san-borja`
- **THEN** obtiene una membresía de médico en `san-borja` pendiente de activación, sin solicitud que aprobar, y la invitación queda canjeada por él

#### Scenario: Recepcionista canjea el código
- **WHEN** una persona canjea un código vigente de recepcionista
- **THEN** obtiene una membresía de recepcionista activa

#### Scenario: Código escrito a mano
- **WHEN** la persona escribe `k7m2qx9p` para la invitación `K7M2-QX9P`
- **THEN** el canje funciona igual que con el código exacto

#### Scenario: Ya tiene ese rol
- **WHEN** quien canjea ya tiene en esa clínica una membresía de ese rol pendiente de activación, activa o suspendida
- **THEN** el servidor responde que ya tiene ese rol en la clínica, y la invitación sigue vigente

#### Scenario: Pedía entrar o tenía una invitación por correo
- **WHEN** una persona con una solicitud de médico, o una invitación por correo de médico aún sin aceptar, canjea un código de médico de esa misma clínica
- **THEN** esa membresía pasa al estado que da el canje, sin crear otra, y la invitación queda canjeada

#### Scenario: Faltan datos
- **WHEN** quien canjea no tiene registrado su teléfono
- **THEN** el servidor rechaza el canje indicando el dato que falta, y la invitación sigue vigente

### Requirement: Uso único, vencimiento y revocación
Una invitación SHALL servir una sola vez. El sistema SHALL rechazar el canje de una invitación ya canjeada, vencida o revocada con el mismo mensaje que el de un código inexistente («El código no es válido o ya no está vigente»), sin revelar cuál de los casos es. Un dueño o administrador de la clínica SHALL poder revocar una invitación vigente. Si dos personas canjean el mismo código a la vez, SHALL ganar solo una.

#### Scenario: Segundo canje
- **WHEN** una segunda persona canjea un código ya canjeado
- **THEN** el servidor responde «El código no es válido o ya no está vigente»

#### Scenario: Código vencido
- **WHEN** alguien canjea un código emitido hace 8 días
- **THEN** el servidor responde «El código no es válido o ya no está vigente»

#### Scenario: Revocación
- **WHEN** un administrador revoca una invitación vigente y luego alguien la canjea
- **THEN** el canje se rechaza y la invitación figura como revocada por ese administrador

### Requirement: Límite de intentos de canje
El sistema SHALL limitar los canjes fallidos a 5 por usuario en una ventana de 15 minutos. Mientras dure el bloqueo, SHALL rechazar todo canje de ese usuario, incluso con un código válido, indicando que espere unos minutos.

#### Scenario: Demasiados intentos
- **WHEN** un usuario falla 5 canjes en 10 minutos y luego prueba un código válido
- **THEN** el servidor rechaza el canje pidiéndole que espere unos minutos, y la invitación sigue vigente

### Requirement: Auditoría de invitaciones
El sistema SHALL registrar de cada invitación quién la emitió y cuándo, y, según el caso, quién la canjeó o la revocó y cuándo. El dueño y los administradores de la clínica SHALL poder ver ese registro en el panel del personal.

#### Scenario: Historial en el panel
- **WHEN** el dueño abre las invitaciones de su clínica
- **THEN** ve cada invitación con su estado (vigente, canjeada, vencida o revocada), quién la emitió y quién la canjeó o revocó
