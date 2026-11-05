-- generic
ALTER TABLE Purchase DROP CONSTRAINT FK_Purchase_2;
ALTER TABLE Purchase ADD CONSTRAINT FK_Purchase_2 FOREIGN KEY (customer) REFERENCES Customer (code) ON DELETE SET NULL;
-- postgresql
ALTER TABLE Purchase DROP CONSTRAINT FK_Purchase_2;
ALTER TABLE Purchase ADD CONSTRAINT FK_Purchase_2 FOREIGN KEY (customer) REFERENCES Customer (code) ON DELETE SET NULL;
-- mysql
ALTER TABLE Purchase DROP FOREIGN KEY FK_Purchase_2;
ALTER TABLE Purchase ADD CONSTRAINT FK_Purchase_2 FOREIGN KEY (customer) REFERENCES Customer (code) ON DELETE SET NULL;
-- sql_server
ALTER TABLE Purchase DROP CONSTRAINT FK_Purchase_2;
ALTER TABLE Purchase ADD CONSTRAINT FK_Purchase_2 FOREIGN KEY (customer) REFERENCES Customer (code) ON DELETE SET NULL;
-- sqlite
PRAGMA foreign_keys = OFF;
BEGIN TRANSACTION;
CREATE TABLE new_Purchase (
    number INTEGER PRIMARY KEY,
    customer INTEGER,
    CONSTRAINT FK_Purchase_2 FOREIGN KEY (customer) REFERENCES Customer (code) ON DELETE SET NULL
);
INSERT INTO new_Purchase (number, customer) SELECT number, customer FROM Purchase;
DROP TABLE Purchase;
ALTER TABLE new_Purchase RENAME TO Purchase;
PRAGMA foreign_key_check;
COMMIT;
PRAGMA foreign_keys = ON;
-- [Information] Table "Purchase" will be rebuilt: SQLite cannot change this with ALTER TABLE.
-- oracle
ALTER TABLE Purchase DROP CONSTRAINT FK_Purchase_2;
ALTER TABLE Purchase ADD CONSTRAINT FK_Purchase_2 FOREIGN KEY (customer) REFERENCES Customer (code) ON DELETE SET NULL;
