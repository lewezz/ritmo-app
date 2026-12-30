-- One row is the whole series; its other dates are worked out when needed.
ALTER TABLE calendar_events ADD COLUMN repeat_days INTEGER
    CHECK (repeat_days IS NULL OR (repeat_days IN (1, 7, 14) AND kind = 'fixed'));
-- Last date it can happen, included.
ALTER TABLE calendar_events ADD COLUMN repeat_until TEXT
    CHECK (repeat_until IS NULL OR repeat_days IS NOT NULL);
-- Dates it does not happen, separated by commas.
ALTER TABLE calendar_events ADD COLUMN skipped_dates TEXT
    CHECK (skipped_dates IS NULL OR (skipped_dates <> '' AND repeat_days IS NOT NULL));
