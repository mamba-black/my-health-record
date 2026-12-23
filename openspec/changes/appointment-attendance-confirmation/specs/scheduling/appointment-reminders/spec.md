## ADDED Requirements

### Requirement: El recordatorio pide confirmar
Si la cita está por confirmar cuando se envía el recordatorio, el texto SHALL pedir al paciente que confirme su asistencia desde «Mis citas».

#### Scenario: Cita por confirmar
- **WHEN** se envía el recordatorio de una cita sin confirmar
- **THEN** el correo pide confirmar la asistencia desde «Mis citas»
