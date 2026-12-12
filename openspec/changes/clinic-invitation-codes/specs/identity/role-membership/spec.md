# Spec Delta

## MODIFIED Requirements

### Requirement: Ingreso a una clínica existente
Quien no pertenece a una clínica SHALL poder entrar por una de tres vías: por invitación por correo de un dueño o administrador (como médico, administrador o recepcionista), canjeando un código de invitación de la clínica (como médico o recepcionista, ver `identity/clinic-invitation`), o pidiéndolo (como médico o recepcionista) y que un dueño o administrador lo apruebe. El canje de un código SHALL admitir sin aprobación. Las tres vías SHALL buscar solo dentro de la Organization raíz de la clínica (ver `identity/organization-root`). Pedir entrar y canjear un código SHALL exigir nombres, apellido paterno, teléfono, documento y una clínica activa.

#### Scenario: Recepcionista pide entrar
- **WHEN** una persona registrada por el enlace de la clínica pide entrar como recepcionista
- **THEN** queda una membresía de recepcionista en estado solicitada, sin ningún permiso en la clínica

#### Scenario: Dueño aprueba la solicitud
- **WHEN** el dueño o un administrador aprueba la solicitud de un recepcionista
- **THEN** la membresía pasa a activa

#### Scenario: Médico aprobado
- **WHEN** el dueño aprueba la solicitud de un médico
- **THEN** la membresía queda pendiente de activación hasta que el médico active su perfil y la clínica confirme su colegiatura

#### Scenario: Médico con código de invitación
- **WHEN** un médico canjea un código de invitación de médico de la clínica
- **THEN** la membresía queda pendiente de activación, igual que si lo hubieran aprobado, sin solicitud que aprobar

#### Scenario: Clínica de otra organización
- **WHEN** una persona cuya cuenta pertenece a otra organización pide entrar a una clínica o canjea un código suyo
- **THEN** el servidor responde que no existe una clínica con ese enlace, o que el código no es válido

#### Scenario: Rechazo
- **WHEN** el dueño rechaza una solicitud
- **THEN** la membresía queda suspendida
