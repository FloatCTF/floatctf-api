-- R5-B: scheduler reliability fields (idempotent).
-- Applied by floatctf-migration when registered; safe on existing DBs.

ALTER TABLE "scheduled_tasks"
    ADD COLUMN IF NOT EXISTS "attempt_count" INTEGER NOT NULL DEFAULT 0;

ALTER TABLE "scheduled_tasks"
    ADD COLUMN IF NOT EXISTS "max_attempts" INTEGER NOT NULL DEFAULT 3;

ALTER TABLE "scheduled_tasks"
    ADD COLUMN IF NOT EXISTS "timeout_secs" INTEGER;

ALTER TABLE "scheduled_tasks"
    ADD COLUMN IF NOT EXISTS "last_error" TEXT;

ALTER TABLE "scheduled_tasks"
    ADD COLUMN IF NOT EXISTS "locked_at" TIMESTAMPTZ;

ALTER TABLE "scheduled_tasks"
    ADD COLUMN IF NOT EXISTS "heartbeat_at" TIMESTAMPTZ;
