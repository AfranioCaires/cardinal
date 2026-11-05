-- generic
ALTER TABLE Purchase ADD CONSTRAINT FK_Purchase_2 FOREIGN KEY (customer) REFERENCES Customer (code) ON DELETE CASCADE;
-- postgresql
ALTER TABLE Purchase ADD CONSTRAINT FK_Purchase_2 FOREIGN KEY (customer) REFERENCES Customer (code) ON DELETE CASCADE;
-- mysql
ALTER TABLE Purchase ADD CONSTRAINT FK_Purchase_2 FOREIGN KEY (customer) REFERENCES Customer (code) ON DELETE CASCADE;
-- sql_server
ALTER TABLE Purchase ADD CONSTRAINT FK_Purchase_2 FOREIGN KEY (customer) REFERENCES Customer (code) ON DELETE CASCADE;
-- sqlite
PRAGMA foreign_keys = OFF;
BEGIN TRANSACTION;
CREATE TABLE new_Purchase (
    number INTEGER PRIMARY KEY,
    customer INTEGER,
    CONSTRAINT FK_Purchase_2 FOREIGN KEY (customer) REFERENCES Customer (code) ON DELETE CASCADE
);
INSERT INTO new_Purchase (number, customer) SELECT number, customer FROM Purchase;
DROP TABLE Purchase;
ALTER TABLE new_Purchase RENAME TO Purchase;
PRAGMA foreign_key_check;
COMMIT;
PRAGMA foreign_keys = ON;
-- [Information] Table "Purchase" will be rebuilt: SQLite cannot change this with ALTER TABLE.
-- oracle
ALTER TABLE Purchase ADD CONSTRAINT FK_Purchase_2 FOREIGN KEY (customer) REFERENCES Customer (code) ON DELETE CASCADE;
