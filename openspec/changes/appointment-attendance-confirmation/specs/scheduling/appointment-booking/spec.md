## REMOVED Requirements

### Requirement: La cita nace confirmada
**Reason**: Las citas con anticipación ahora esperan confirmación de asistencia.
**Migration**: Las citas existentes se marcan como confirmadas.

## ADDED Requirements

### Requirement: Confirmación de asistencia
Toda cita reservada SHALL ocupar su cupo desde el primer momento, sin aprobación de la clínica. Si empieza dentro de la anticipación del recordatorio (24 horas por defecto) SHALL quedar confirmada; si no, SHALL quedar por confirmar. El paciente SHALL poder confirmarla desde que se abre esa ventana y hasta que empiece; la recepción o el médico de la cita, en cualquier momento antes de que empiece. Una cita sin confirmar SHALL NOT cancelarse ni liberar su cupo automáticamente. Al reprogramarla, la regla SHALL aplicarse de nuevo.

#### Scenario: Cita del mismo día
- **WHEN** un paciente reserva un cupo que empieza dentro de 3 horas
- **THEN** la cita queda confirmada

#### Scenario: Cita con una semana de anticipación
- **WHEN** un paciente reserva un cupo para dentro de una semana
- **THEN** la cita queda reservada y por confirmar, y el cupo deja de ofrecerse

#### Scenario: Confirmación antes de tiempo
- **WHEN** el paciente intenta confirmarla seis días antes
- **THEN** el servidor la rechaza indicando que podrá confirmar desde un día antes

#### Scenario: Recepción confirma por teléfono
- **WHEN** un recepcionista marca como confirmada una cita de su clínica
- **THEN** la cita queda confirmada y se registra quién y cuándo
