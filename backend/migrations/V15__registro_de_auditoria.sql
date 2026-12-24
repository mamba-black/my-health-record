-- Inserta un evento de auditoría. Cada contexto abre su propia conexión, así que la
-- llama dentro de la transacción de su cambio: o se guardan ambos o ninguno.
CREATE FUNCTION platform.record_audit(
    p_id uuid,
    p_actor_type text,
    p_actor_id uuid,
    p_operation text,
    p_network_id uuid,
    p_organization_id uuid,
    p_reason text,
    p_before jsonb,
    p_after jsonb)
    RETURNS uuid
    LANGUAGE sql AS
$$
INSERT INTO platform.audit_event
    (id, actor_type, actor_id, operation, network_id, organization_id, reason, before, after)
VALUES (p_id, p_actor_type, p_actor_id, p_operation, p_network_id, p_organization_id, p_reason,
        p_before, p_after)
RETURNING id
$$;
