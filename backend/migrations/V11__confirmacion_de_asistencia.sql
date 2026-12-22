-- Confirmación de asistencia (cambio appointment-attendance-confirmation).
--
-- Una cita reservada con anticipación queda por confirmar (`confirmed_at` nulo) hasta
-- que el paciente o la clínica la confirmen. No cambia su estado ni libera el cupo.

ALTER TABLE scheduling.appointment
    ADD COLUMN IF NOT EXISTS confirmed_at TIMESTAMPTZ,
    ADD COLUMN IF NOT EXISTS confirmed_by uuid;

-- Las citas anteriores a este cambio nacieron confirmadas.
UPDATE scheduling.appointment
SET confirmed_at = created_at, confirmed_by = booked_by
WHERE confirmed_at IS NULL;
