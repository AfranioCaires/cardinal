-- migrate:up
CREATE TABLE profile (id uuid PRIMARY KEY);
-- migrate:down
DROP TABLE profile;
