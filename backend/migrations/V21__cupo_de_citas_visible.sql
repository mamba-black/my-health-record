-- Dice si la red ya usó sus citas del mes, sin consumir ninguna.
CREATE FUNCTION subscription.appointment_limit_reached(p_network_id uuid) RETURNS boolean
    LANGUAGE sql STABLE AS
$$
SELECT EXISTS (SELECT 1
               FROM subscription.network_subscription s
                        JOIN subscription.plan_limits l ON l.plan = s.plan
                        JOIN subscription.monthly_usage u ON u.network_id = s.network_id
               WHERE s.network_id = p_network_id
                 AND u.month = date_trunc('month', now() AT TIME ZONE 'America/Lima')::date
                 AND u.appointments >= l.appointments_per_month)
$$;
