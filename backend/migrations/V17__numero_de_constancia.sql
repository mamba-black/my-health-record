-- Número correlativo de la constancia interna de cada pago.
ALTER TABLE subscription.payment
    ADD COLUMN IF NOT EXISTS receipt_number BIGINT GENERATED ALWAYS AS IDENTITY UNIQUE;
