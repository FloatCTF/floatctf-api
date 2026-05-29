ALTER TABLE users ADD COLUMN avatar TEXT DEFAULT NULL;

CREATE TABLE IF NOT EXISTS "kv_store" (
    "key"         TEXT PRIMARY KEY,
    "value"       JSONB NOT NULL,
    "expires_at"  TIMESTAMPTZ,
    "created_at"  TIMESTAMPTZ NOT NULL DEFAULT now(),
    "updated_at"  TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS "idx_kv_store_expires_at"
    ON "kv_store" ("expires_at") WHERE "expires_at" IS NOT NULL;

CREATE TABLE IF NOT EXISTS "oob_tokens" (
    "id" UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    "user_id" UUID NOT NULL REFERENCES "users" ("id") ON DELETE CASCADE,
    "name" TEXT NULL,
    "token" TEXT NOT NULL UNIQUE,
    "enabled" BOOLEAN NOT NULL DEFAULT TRUE,
    "last_used_at" TIMESTAMPTZ NULL,
    "expires_at" TIMESTAMPTZ NULL,
    "created_at" TIMESTAMPTZ NOT NULL DEFAULT now(),
    "updated_at" TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE TABLE IF NOT EXISTS "oob_records" (
    "id" UUID PRIMARY KEY DEFAULT uuid_generate_v4(),
    "user_id" UUID NOT NULL REFERENCES "users" ("id") ON DELETE CASCADE,
    "token_id" UUID NOT NULL REFERENCES "oob_tokens" ("id") ON DELETE CASCADE,
    "method" TEXT NOT NULL,
    "path" TEXT NOT NULL,
    "query" TEXT NULL,
    "ip_address" TEXT NULL,
    "user_agent" TEXT NULL,
    "headers" TEXT NOT NULL,
    "body" TEXT NOT NULL,
    "created_at" TIMESTAMPTZ NOT NULL DEFAULT now()
);

CREATE INDEX IF NOT EXISTS "idx_oob_tokens_user_id" ON "oob_tokens" ("user_id");
CREATE INDEX IF NOT EXISTS "idx_oob_tokens_token" ON "oob_tokens" ("token");
CREATE INDEX IF NOT EXISTS "idx_oob_tokens_enabled" ON "oob_tokens" ("enabled");
CREATE INDEX IF NOT EXISTS "idx_oob_records_user_id" ON "oob_records" ("user_id");
CREATE INDEX IF NOT EXISTS "idx_oob_records_token_id" ON "oob_records" ("token_id");
CREATE INDEX IF NOT EXISTS "idx_oob_records_created_at" ON "oob_records" ("created_at" DESC);
CREATE INDEX IF NOT EXISTS "idx_oob_records_user_created_at" ON "oob_records" ("user_id", "created_at" DESC);
CREATE INDEX IF NOT EXISTS "idx_oob_records_token_created_at" ON "oob_records" ("token_id", "created_at" DESC);
