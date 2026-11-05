-- generic
ALTER TABLE Customer ALTER COLUMN name SET DATA TYPE VARCHAR(40);
-- [Warning] Column "Customer.name" changes from VARCHAR(80) to VARCHAR(40), which may truncate or lose data.
-- postgresql
ALTER TABLE Customer ALTER COLUMN name TYPE VARCHAR(40);
-- [Warning] Column "Customer.name" changes from VARCHAR(80) to VARCHAR(40), which may truncate or lose data.
-- mysql
ALTER TABLE Customer MODIFY COLUMN name VARCHAR(40);
-- [Warning] Column "Customer.name" changes from VARCHAR(80) to VARCHAR(40), which may truncate or lose data.
-- sql_server
ALTER TABLE Customer ALTER COLUMN name NVARCHAR(40) NULL;
-- [Warning] Column "Customer.name" changes from VARCHAR(80) to VARCHAR(40), which may truncate or lose data.
-- sqlite
-- [Information] In SQLite, the new type of "Customer.name" has the same affinity; nothing to change.
-- oracle
ALTER TABLE Customer MODIFY (name VARCHAR2(40));
-- [Warning] Column "Customer.name" changes from VARCHAR(80) to VARCHAR(40), which may truncate or lose data.
