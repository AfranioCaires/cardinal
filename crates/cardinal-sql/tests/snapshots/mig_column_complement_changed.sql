-- generic
ALTER TABLE Customer ALTER COLUMN name SET NOT NULL;
ALTER TABLE Customer ALTER COLUMN name SET DEFAULT 'x';
-- [Warning] Column "Customer.name" becomes NOT NULL; this fails if there are null values.
-- postgresql
ALTER TABLE Customer ALTER COLUMN name SET NOT NULL;
ALTER TABLE Customer ALTER COLUMN name SET DEFAULT 'x';
-- [Warning] Column "Customer.name" becomes NOT NULL; this fails if there are null values.
-- mysql
ALTER TABLE Customer MODIFY COLUMN name VARCHAR(80) NOT NULL DEFAULT 'x';
-- [Warning] Column "Customer.name" becomes NOT NULL; this fails if there are null values.
-- sql_server
ALTER TABLE Customer ALTER COLUMN name NVARCHAR(80) NOT NULL;
ALTER TABLE Customer ADD DEFAULT 'x' FOR name;
-- [Warning] Column "Customer.name" becomes NOT NULL; this fails if there are null values.
-- sqlite
PRAGMA foreign_keys = OFF;
BEGIN TRANSACTION;
CREATE TABLE new_Customer (
    code INTEGER PRIMARY KEY,
    name TEXT NOT NULL DEFAULT 'x',
    email TEXT UNIQUE
);
INSERT INTO new_Customer (code, name, email) SELECT code, name, email FROM Customer;
DROP TABLE Customer;
ALTER TABLE new_Customer RENAME TO Customer;
PRAGMA foreign_key_check;
COMMIT;
PRAGMA foreign_keys = ON;
-- [Warning] Column "Customer.name" becomes NOT NULL; this fails if there are null values.
-- [Information] Table "Customer" will be rebuilt: SQLite cannot change this with ALTER TABLE.
-- oracle
ALTER TABLE Customer MODIFY (name DEFAULT 'x' NOT NULL);
-- [Warning] Column "Customer.name" becomes NOT NULL; this fails if there are null values.
