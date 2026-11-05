-- generic
ALTER TABLE Customer ADD PRIMARY KEY (code);
-- postgresql
ALTER TABLE Customer ADD PRIMARY KEY (code);
-- mysql
ALTER TABLE Customer ADD PRIMARY KEY (code);
-- sql_server
ALTER TABLE Customer ADD CONSTRAINT PK_Customer PRIMARY KEY (code);
-- sqlite
PRAGMA foreign_keys = OFF;
BEGIN TRANSACTION;
CREATE TABLE new_Customer (
    code INTEGER PRIMARY KEY,
    name TEXT,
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
ALTER TABLE Customer ADD CONSTRAINT PK_Customer PRIMARY KEY (code);
