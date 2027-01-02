CREATE TABLE IF NOT EXISTS dev.xvpn_users (
 id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
 username text NOT NULL UNIQUE,
 passhash text NOT NULL,
 admin boolean NOT NULL DEFAULT false,
 enabled boolean NOT NULL DEFAULT true,
 expires_at timestamptz,
 quota bigint NOT NULL DEFAULT 0 CHECK (quota >= 0),
 used bigint NOT NULL DEFAULT 0 CHECK (used >= 0),
 generation bigint NOT NULL DEFAULT 1,
 created_at timestamptz NOT NULL DEFAULT now()
);
-- Keep existing subscriptions on their original route until their owner opts in.
ALTER TABLE dev.xvpn_users ADD COLUMN IF NOT EXISTS smart_routing boolean NOT NULL DEFAULT false;
-- Admin-only remarks. Existing rows stay empty; ordinary users never receive this field.
ALTER TABLE dev.xvpn_users ADD COLUMN IF NOT EXISTS note text NOT NULL DEFAULT '';
CREATE TABLE IF NOT EXISTS dev.xvpn_sessions (
 digest text PRIMARY KEY,
 uid bigint NOT NULL REFERENCES dev.xvpn_users(id) ON DELETE CASCADE,
 expires_at timestamptz NOT NULL
);
CREATE TABLE IF NOT EXISTS dev.xvpn_audit (
 id bigint GENERATED ALWAYS AS IDENTITY PRIMARY KEY,
 actor text NOT NULL,
 action text NOT NULL,
 subject text NOT NULL,
 at timestamptz NOT NULL DEFAULT now()
);
CREATE TABLE IF NOT EXISTS dev.xvpn_node (
 id int PRIMARY KEY CHECK (id=1),
 enabled boolean NOT NULL DEFAULT true,
 label text NOT NULL DEFAULT '美国 · 01',
 watermark bigint NOT NULL DEFAULT 0,
 revision bigint NOT NULL DEFAULT 1
);
INSERT INTO dev.xvpn_node(id) VALUES(1) ON CONFLICT DO NOTHING;
-- Hourly buckets in UTC instants of Asia/Shanghai hour starts. Lifetime `used` cannot be split by month or hour.
CREATE TABLE IF NOT EXISTS dev.xvpn_usage_hourly (
 uid bigint NOT NULL,
 hour timestamptz NOT NULL,
 bytes bigint NOT NULL DEFAULT 0 CHECK (bytes >= 0),
 PRIMARY KEY (uid, hour)
);
CREATE INDEX IF NOT EXISTS xvpn_usage_hourly_hour ON dev.xvpn_usage_hourly (hour);
CREATE TABLE IF NOT EXISTS dev.xvpn_usage_meta (
 id int PRIMARY KEY CHECK (id=1),
 started_at timestamptz NOT NULL DEFAULT now()
);
INSERT INTO dev.xvpn_usage_meta(id) VALUES(1) ON CONFLICT DO NOTHING;
