-- generic
ALTER TABLE Customer ADD COLUMN tax_id CHAR(11) NOT NULL;
ALTER TABLE Customer ADD UNIQUE (tax_id);
-- [Warning] The new column "Customer.tax_id" is NOT NULL without DEFAULT; this fails if the table has rows.
-- postgresql
ALTER TABLE Customer ADD COLUMN tax_id CHAR(11) NOT NULL;
ALTER TABLE Customer ADD UNIQUE (tax_id);
-- [Warning] The new column "Customer.tax_id" is NOT NULL without DEFAULT; this fails if the table has rows.
-- mysql
ALTER TABLE Customer ADD COLUMN tax_id CHAR(11) NOT NULL;
ALTER TABLE Customer ADD UNIQUE (tax_id);
-- [Warning] The new column "Customer.tax_id" is NOT NULL without DEFAULT; this fails if the table has rows.
-- sql_server
ALTER TABLE Customer ADD tax_id NCHAR(11) NOT NULL;
ALTER TABLE Customer ADD CONSTRAINT UQ_Customer_tax_id UNIQUE (tax_id);
-- [Warning] The new column "Customer.tax_id" is NOT NULL without DEFAULT; this fails if the table has rows.
-- sqlite
PRAGMA foreign_keys = OFF;
BEGIN TRANSACTION;
CREATE TABLE new_Customer (
    code INTEGER PRIMARY KEY,
    name TEXT,
    email TEXT UNIQUE,
    tax_id TEXT NOT NULL UNIQUE
);
INSERT INTO new_Customer (code, name, email) SELECT code, name, email FROM Customer;
DROP TABLE Customer;
ALTER TABLE new_Customer RENAME TO Customer;
PRAGMA foreign_key_check;
COMMIT;
PRAGMA foreign_keys = ON;
-- [Information] Table "Customer" will be rebuilt: SQLite cannot change this with ALTER TABLE.
-- oracle
ALTER TABLE Customer ADD (tax_id CHAR(11) NOT NULL);
ALTER TABLE Customer ADD CONSTRAINT UQ_Customer_tax_id UNIQUE (tax_id);
-- [Warning] The new column "Customer.tax_id" is NOT NULL without DEFAULT; this fails if the table has rows.
