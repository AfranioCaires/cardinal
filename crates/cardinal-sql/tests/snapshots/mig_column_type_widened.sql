-- generic
ALTER TABLE Customer ALTER COLUMN name SET DATA TYPE VARCHAR(120);
-- postgresql
ALTER TABLE Customer ALTER COLUMN name TYPE VARCHAR(120);
-- mysql
ALTER TABLE Customer MODIFY COLUMN name VARCHAR(120);
-- sql_server
ALTER TABLE Customer ALTER COLUMN name NVARCHAR(120) NULL;
-- sqlite
-- [Information] In SQLite, the new type of "Customer.name" has the same affinity; nothing to change.
-- oracle
ALTER TABLE Customer MODIFY (name VARCHAR2(120));
