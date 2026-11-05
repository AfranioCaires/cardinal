-- generic
ALTER TABLE Customer ADD UNIQUE (name);
-- postgresql
ALTER TABLE Customer ADD UNIQUE (name);
-- mysql
ALTER TABLE Customer ADD UNIQUE (name);
-- sql_server
ALTER TABLE Customer ADD CONSTRAINT UQ_Customer_name UNIQUE (name);
-- sqlite
PRAGMA foreign_keys = OFF;
BEGIN TRANSACTION;
CREATE TABLE new_Customer (
    code INTEGER PRIMARY KEY,
    name TEXT UNIQUE,
    email TEXT UNIQUE
);
INSERT INTO new_Customer (code, name, email) SELECT code, name, email FROM Customer;
DROP TABLE Customer;
ALTER TABLE new_Customer RENAME TO Customer;
PRAGMA foreign_key_check;
COMMIT;
PRAGMA foreign_keys = ON;
-- [Information] Table "Customer" will be rebuilt: SQLite cannot change this with ALTER TABLE.
-- oracle
ALTER TABLE Customer ADD CONSTRAINT UQ_Customer_name UNIQUE (name);
