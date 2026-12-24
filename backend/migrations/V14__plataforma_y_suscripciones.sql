-- Operación de la plataforma y suscripción de cada red clínica.
--
-- - `platform`: operadores de ClickCare y auditoría de lo que hacen.
-- - `subscription`: lo que cada red contrata y paga. No es `billing`, que es lo que la
--   clínica cobra a sus pacientes.
--
-- Esta migración no restringe a nadie: solo prepara los datos.
CREATE SCHEMA IF NOT EXISTS platform;
CREATE SCHEMA IF NOT EXISTS subscription;

-- Toasty no califica las tablas por esquema (ver V1). Afecta solo a sesiones nuevas.
DO $$
BEGIN
    EXECUTE format(
        'ALTER DATABASE %I SET search_path TO identity, administration, subscription, platform, public',
        current_database()
    );
END
$$;

-- ── platform ────────────────────────────────────────────────────────────────

-- Un operador no es una cuenta de `identity`: no pertenece a ninguna red.
CREATE TABLE platform.operator
(
    id                    uuid PRIMARY KEY,
    email                 TEXT        NOT NULL,
    google_sub            TEXT UNIQUE, -- se fija en el primer ingreso
    totp_secret_encrypted BYTEA,
    totp_last_step        BIGINT,      -- último paso usado: impide reutilizar un código
    failed_attempts       INTEGER     NOT NULL DEFAULT 0,
    first_failed_at       TIMESTAMPTZ,
    locked_until          TIMESTAMPTZ,
    active                BOOLEAN     NOT NULL DEFAULT TRUE,
    created_at            TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at            TIMESTAMPTZ NOT NULL DEFAULT now(),

    CONSTRAINT uq_operator_email UNIQUE (email),
    CONSTRAINT ck_operator_email_lowercase CHECK (email = lower(email))
);

CREATE TABLE platform.audit_event
(
    id              uuid PRIMARY KEY,
    actor_type      VARCHAR(20) NOT NULL,
    actor_id        uuid, -- nulo cuando el actor es la línea de comandos
    operation       VARCHAR(60) NOT NULL,
    network_id      uuid,
    organization_id uuid,
    reason          TEXT,
    before          JSONB,
    after           JSONB,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),

    CONSTRAINT ck_audit_event_actor CHECK (
        (actor_type = 'CLI' AND actor_id IS NULL)
        OR (actor_type IN ('OPERATOR', 'OWNER') AND actor_id IS NOT NULL))
);

CREATE INDEX idx_audit_event_created ON platform.audit_event (created_at DESC);
CREATE INDEX idx_audit_event_organization ON platform.audit_event (organization_id, created_at DESC);
CREATE INDEX idx_audit_event_network ON platform.audit_event (network_id, created_at DESC);
CREATE INDEX idx_audit_event_actor ON platform.audit_event (actor_id, created_at DESC);

CREATE FUNCTION platform.reject_audit_change() RETURNS trigger
    LANGUAGE plpgsql AS
$$
BEGIN
    RAISE EXCEPTION 'platform.audit_event solo admite inserciones (%)', TG_OP;
END
$$;

CREATE TRIGGER trg_audit_event_append_only
    BEFORE UPDATE OR DELETE OR TRUNCATE
    ON platform.audit_event
    FOR EACH STATEMENT
EXECUTE FUNCTION platform.reject_audit_change();

-- ── subscription ────────────────────────────────────────────────────────────

CREATE TABLE subscription.network_subscription
(
    network_id               uuid PRIMARY KEY, -- referencia débil a administration.clinical_network
    plan                     VARCHAR(20) NOT NULL DEFAULT 'FREE',
    contracted_practitioners INTEGER     NOT NULL DEFAULT 1,
    -- Último día de servicio sin pago. Obligatorio en un plan pagado, para que su
    -- etapa siempre se pueda calcular.
    courtesy_through         DATE,
    created_at               TIMESTAMPTZ NOT NULL DEFAULT now(),
    updated_at               TIMESTAMPTZ NOT NULL DEFAULT now(),

    CONSTRAINT ck_subscription_plan CHECK (plan IN ('FREE', 'AGENDA', 'CLINIC')),
    CONSTRAINT ck_subscription_practitioners CHECK (contracted_practitioners >= 1),
    CONSTRAINT ck_subscription_coverage CHECK (plan = 'FREE' OR courtesy_through IS NOT NULL)
);

CREATE TABLE subscription.payment
(
    id            uuid PRIMARY KEY,
    network_id    uuid        NOT NULL,
    amount_cents  BIGINT      NOT NULL,
    currency      CHAR(3)     NOT NULL DEFAULT 'PEN',
    method        VARCHAR(20) NOT NULL,
    reference     TEXT        NOT NULL,
    paid_on       DATE        NOT NULL,
    period_start  DATE        NOT NULL,
    period_end    DATE        NOT NULL,
    registered_by uuid        NOT NULL, -- platform.operator
    created_at    TIMESTAMPTZ NOT NULL DEFAULT now(),
    voided_at     TIMESTAMPTZ,
    voided_by     uuid,
    void_reason   TEXT,

    CONSTRAINT ck_payment_amount CHECK (amount_cents > 0),
    CONSTRAINT ck_payment_currency CHECK (currency = 'PEN'),
    CONSTRAINT ck_payment_method CHECK (method IN ('TRANSFER', 'YAPE', 'PLIN', 'CASH', 'OTHER')),
    CONSTRAINT ck_payment_period CHECK (period_end >= period_start),
    CONSTRAINT ck_payment_void CHECK (num_nonnulls(voided_at, voided_by, void_reason) IN (0, 3))
);

CREATE INDEX idx_payment_network ON subscription.payment (network_id);
CREATE UNIQUE INDEX uq_payment_method_reference
    ON subscription.payment (method, reference)
    WHERE voided_at IS NULL;

-- Citas creadas por la red en cada mes calendario de Lima.
CREATE TABLE subscription.monthly_usage
(
    network_id   uuid    NOT NULL,
    month        DATE    NOT NULL,
    appointments INTEGER NOT NULL,

    PRIMARY KEY (network_id, month),
    CONSTRAINT ck_monthly_usage_month CHECK (extract(day FROM month) = 1)
);

-- Avisos al dueño: la clave evita repetir el mismo aviso de un vencimiento.
CREATE TABLE subscription.notice
(
    network_id      uuid        NOT NULL,
    covered_through DATE        NOT NULL,
    kind            VARCHAR(30) NOT NULL,
    created_at      TIMESTAMPTZ NOT NULL DEFAULT now(),
    sent_at         TIMESTAMPTZ,

    PRIMARY KEY (network_id, covered_through, kind)
);

-- Cuenta una cita del mes si queda cupo y dice si se pudo. Se llama en la transacción
-- que crea la cita: si la cita se revierte, el consumo también. Dos reservas a la vez
-- se ordenan por el bloqueo de la fila, así que nunca superan el tope.
-- `p_limit` nulo: sin tope, solo cuenta.
CREATE FUNCTION subscription.consume_appointment(p_network_id uuid, p_month date, p_limit integer)
    RETURNS boolean
    LANGUAGE plpgsql AS
$$
BEGIN
    IF p_limit IS NOT NULL AND p_limit <= 0 THEN
        RETURN FALSE;
    END IF;
    INSERT INTO subscription.monthly_usage AS usage (network_id, month, appointments)
    VALUES (p_network_id, p_month, 1)
    ON CONFLICT (network_id, month) DO UPDATE
        SET appointments = usage.appointments + 1
        WHERE p_limit IS NULL OR usage.appointments < p_limit;
    RETURN FOUND;
END
$$;

-- Toda red nace con su suscripción Gratis: así nunca hay una red sin ella.
CREATE FUNCTION subscription.create_for_network() RETURNS trigger
    LANGUAGE plpgsql AS
$$
BEGIN
    INSERT INTO subscription.network_subscription (network_id)
    VALUES (NEW.id)
    ON CONFLICT (network_id) DO NOTHING;
    RETURN NEW;
END
$$;

CREATE TRIGGER trg_clinical_network_subscription
    AFTER INSERT
    ON administration.clinical_network
    FOR EACH ROW
EXECUTE FUNCTION subscription.create_for_network();

-- Relleno: las redes que ya existían, también las que no tienen dueño, reciben 90 días
-- del plan Agenda con tantos médicos como los que ya tienen activos.
INSERT INTO subscription.network_subscription
    (network_id, plan, contracted_practitioners, courtesy_through)
SELECT n.id,
       'AGENDA',
       greatest(1, (SELECT count(DISTINCT m.user_id)
                    FROM administration.membership m
                    JOIN administration.organization o ON o.id = m.organization_id
                    WHERE o.network_id = n.id
                      AND m.role = 'PRACTITIONER'
                      AND m.status = 'ACTIVE')),
       (now() AT TIME ZONE 'America/Lima')::date + 90
FROM administration.clinical_network n;

-- ── Suspensión de una clínica por el operador ───────────────────────────────

-- Reactivar devuelve la clínica al estado que tenía, no siempre a ACTIVE.
ALTER TABLE administration.organization
    ADD COLUMN suspended_from_status VARCHAR(20),
    ADD COLUMN suspended_at          TIMESTAMPTZ,
    ADD COLUMN suspension_reason     TEXT,
    ADD CONSTRAINT ck_organization_suspended_from
        CHECK (suspended_from_status IN ('PENDING_SETUP', 'ACTIVE'));
