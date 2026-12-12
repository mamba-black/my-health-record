# Spec Delta

## ADDED Requirements

### Requirement: Alta con código de invitación
Cuando alguien se registra como médico o recepcionista por el enlace de una clínica, el formulario SHALL ofrecer escribir un código de invitación, ya puesto si llegó por un enlace de invitación (`…/unirse?codigo=…`). Con código, el sistema SHALL registrar la cuenta y canjearlo (ver `identity/clinic-invitation`). Sin código, SHALL seguir el flujo existente de pedir entrar. Si el canje falla, la cuenta SHALL quedar creada, y el sistema SHALL decir por qué falló y ofrecer pedir entrar.

#### Scenario: Médico llega por el enlace de invitación
- **WHEN** una persona abre el enlace de invitación `/c/san-borja/unirse?codigo=K7M2-QX9P` y se registra como médico
- **THEN** el formulario muestra el código ya escrito, y al terminar el alta tiene una membresía de médico en `san-borja` pendiente de activación, sin solicitud que aprobar

#### Scenario: Recepcionista escribe el código a mano
- **WHEN** una persona se registra como recepcionista desde el subdominio de la clínica y escribe el código que le dictaron
- **THEN** al terminar el alta tiene una membresía de recepcionista activa en esa clínica

#### Scenario: Médico sin código
- **WHEN** una persona se registra como médico desde el subdominio de la clínica y deja vacío el código
- **THEN** queda una solicitud de médico en estado solicitada que el dueño o un administrador debe aceptar

#### Scenario: Código vencido en el alta
- **WHEN** una persona se registra como médico con un código vencido
- **THEN** su cuenta queda creada, ve «El código no es válido o ya no está vigente» y se le ofrece pedir entrar a la clínica

#### Scenario: Código de otra clínica
- **WHEN** una persona se registra desde el subdominio `san-borja` con un código emitido por la clínica `miraflores` de la misma red
- **THEN** el código se canjea en `miraflores`, la clínica que lo emitió, porque el código manda sobre el subdominio
