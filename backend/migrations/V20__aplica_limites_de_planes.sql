-- Los topes de cada plan se hacen cumplir en la misma transacción que consume.

INSERT INTO subscription.plan_limits (plan, max_practitioners, appointments_per_month)
VALUES ('FREE', 1, 50), ('AGENDA', NULL, NULL), ('CLINIC', NULL, NULL)
ON CONFLICT (plan) DO NOTHING;

-- Las citas ya creadas este mes (Lima) también cuentan.
INSERT INTO subscription.monthly_usage (network_id, month, appointments)
SELECT network_id, date_trunc('month', now() AT TIME ZONE 'America/Lima')::date, count(*)
FROM scheduling.appointment
WHERE date_trunc('month', created_at AT TIME ZONE 'America/Lima')
          = date_trunc('month', now() AT TIME ZONE 'America/Lima')
GROUP BY network_id
ON CONFLICT (network_id, month) DO NOTHING;

-- Toda cita nueva (propia, de recepción o sobrecupo) consume cupo. Reprogramar es un
-- UPDATE y no cuenta.
CREATE FUNCTION subscription.enforce_appointment_limit() RETURNS trigger
    LANGUAGE plpgsql AS
$$
DECLARE
    v_limit integer;
BEGIN
    SELECT l.appointments_per_month INTO v_limit
    FROM subscription.network_subscription s
             JOIN subscription.plan_limits l ON l.plan = s.plan
    WHERE s.network_id = NEW.network_id;

    IF NOT subscription.consume_appointment(
            NEW.network_id, date_trunc('month', now() AT TIME ZONE 'America/Lima')::date, v_limit) THEN
        RAISE EXCEPTION 'limit_appointments';
    END IF;
    RETURN NEW;
END
$$;

CREATE TRIGGER trg_appointment_limit
    AFTER INSERT
    ON scheduling.appointment
    FOR EACH ROW
EXECUTE FUNCTION subscription.enforce_appointment_limit();

-- Toda activación de un médico respeta el tope de la red. Un médico cuenta una vez
-- aunque atienda en varias clínicas.
CREATE FUNCTION subscription.enforce_practitioner_limit() RETURNS trigger
    LANGUAGE plpgsql AS
$$
DECLARE
    v_network uuid;
    v_limit   integer;
    v_others  bigint;
BEGIN
    IF TG_OP = 'UPDATE' AND OLD.status = 'ACTIVE' AND OLD.role = 'PRACTITIONER' THEN
        RETURN NEW;
    END IF;

    SELECT network_id INTO v_network
    FROM administration.organization
    WHERE id = NEW.organization_id;

    -- El bloqueo ordena dos activaciones simultáneas de la misma red.
    SELECT coalesce(l.max_practitioners, s.contracted_practitioners) INTO v_limit
    FROM subscription.network_subscription s
             LEFT JOIN subscription.plan_limits l ON l.plan = s.plan
    WHERE s.network_id = v_network
        FOR UPDATE OF s;

    IF v_limit IS NULL OR EXISTS (SELECT 1
                                  FROM administration.membership m
                                           JOIN administration.organization o ON o.id = m.organization_id
                                  WHERE o.network_id = v_network
                                    AND m.user_id = NEW.user_id
                                    AND m.role = 'PRACTITIONER'
                                    AND m.status = 'ACTIVE'
                                    AND m.id <> NEW.id) THEN
        RETURN NEW;
    END IF;

    SELECT count(DISTINCT m.user_id) INTO v_others
    FROM administration.membership m
             JOIN administration.organization o ON o.id = m.organization_id
    WHERE o.network_id = v_network
      AND m.role = 'PRACTITIONER'
      AND m.status = 'ACTIVE'
      AND m.user_id <> NEW.user_id;

    IF v_others >= v_limit THEN
        RAISE EXCEPTION 'limit_practitioners';
    END IF;
    RETURN NEW;
END
$$;

CREATE TRIGGER trg_practitioner_limit
    AFTER INSERT OR UPDATE OF status
    ON administration.membership
    FOR EACH ROW
    WHEN (NEW.role = 'PRACTITIONER' AND NEW.status = 'ACTIVE')
EXECUTE FUNCTION subscription.enforce_practitioner_limit();
