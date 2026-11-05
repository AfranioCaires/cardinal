-- generic
ALTER TABLE Purchase DROP CONSTRAINT FK_Purchase_2;
-- postgresql
ALTER TABLE Purchase DROP CONSTRAINT FK_Purchase_2;
-- mysql
ALTER TABLE Purchase DROP FOREIGN KEY FK_Purchase_2;
-- sql_server
ALTER TABLE Purchase DROP CONSTRAINT FK_Purchase_2;
-- sqlite
PRAGMA foreign_keys = OFF;
BEGIN TRANSACTION;
CREATE TABLE new_Purchase (
    number INTEGER PRIMARY KEY,
    customer INTEGER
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
