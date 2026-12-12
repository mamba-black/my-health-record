-- Atención inmediata (sobrecupo): el paciente que llega sin cita y recepción registra
-- como adicional del médico de turno (cambio walk-in-attention).
--
-- El sobrecupo es una cita con `kind = 'WALK_IN'`: nace «llegó» y no ocupa cupo, por
-- eso la exclusión de horarios solo cuenta las citas programadas. El médico puede
-- rechazarlo (`REJECTED`). El límite diario es por médico y clínica.

ALTER TABLE scheduling.appointment
    ADD COLUMN IF NOT EXISTS kind        VARCHAR(10) NOT NULL DEFAULT 'SCHEDULED', -- SCHEDULED | WALK_IN
    ADD COLUMN IF NOT EXISTS rejected_by uuid,
    ADD COLUMN IF NOT EXISTS rejected_at TIMESTAMPTZ;

COMMENT ON COLUMN scheduling.appointment.status IS 'BOOKED | ARRIVED | CANCELLED | NOSHOW | REJECTED';

ALTER TABLE scheduling.appointment
    DROP CONSTRAINT IF EXISTS ex_appointment_practitioner_overlap;
ALTER TABLE scheduling.appointment
    ADD CONSTRAINT ex_appointment_practitioner_overlap
        EXCLUDE USING gist (network_id WITH =, practitioner_user_id WITH =, period WITH &&)
        WHERE (status IN ('BOOKED', 'ARRIVED') AND kind = 'SCHEDULED');

-- Cuenta de sobrecupos del día de un médico en una clínica.
CREATE INDEX IF NOT EXISTS idx_appointment_walk_in
    ON scheduling.appointment (organization_id, practitioner_user_id, arrived_at)
    WHERE kind = 'WALK_IN';

ALTER TABLE scheduling.schedule
    ADD COLUMN IF NOT EXISTS max_walk_ins_per_day SMALLINT NOT NULL DEFAULT 3
        CHECK (max_walk_ins_per_day BETWEEN 0 AND 50);
