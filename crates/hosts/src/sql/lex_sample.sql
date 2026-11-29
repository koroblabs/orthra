-- Users of the app.
/* A block
   comment. */
CREATE TABLE IF NOT EXISTS app.users (
  user_id uuid PRIMARY KEY DEFAULT gen_random_uuid(),
  org_id uuid REFERENCES orgs (org_id),
  CONSTRAINT users_unique UNIQUE (user_id)
);
CREATE UNIQUE INDEX IF NOT EXISTS idx_users_name ON app.users (user_id);
CREATE VIEW active_users AS SELECT user_id FROM app.users u JOIN orgs o ON o.id = u.org_id;
CREATE TYPE mood AS ENUM ('happy', 'sad');
CREATE SCHEMA IF NOT EXISTS billing;
CREATE FUNCTION add_one(input_value int) RETURNS int AS $$ SELECT input_value + 1 $$ LANGUAGE sql;
ALTER TABLE app.users ADD COLUMN IF NOT EXISTS nick_name text;
INSERT INTO app.users (user_id, nick_name) VALUES (1, 'alice');
