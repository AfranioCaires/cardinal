-- generic
ALTER TABLE Purchase DROP CONSTRAINT FK_Purchase_2;
ALTER TABLE Customer RENAME TO Customers;
ALTER TABLE Customers RENAME COLUMN email TO e_mail;
ALTER TABLE Customers ADD COLUMN phone VARCHAR(20);
ALTER TABLE Purchase DROP COLUMN customer;
-- [Warning] Column "Purchase.customer" will be dropped and its data will be lost.
-- postgresql
ALTER TABLE Purchase DROP CONSTRAINT FK_Purchase_2;
ALTER TABLE Customer RENAME TO Customers;
ALTER TABLE Customers RENAME COLUMN email TO e_mail;
ALTER TABLE Customers ADD COLUMN phone VARCHAR(20);
ALTER TABLE Purchase DROP COLUMN customer;
-- [Warning] Column "Purchase.customer" will be dropped and its data will be lost.
-- mysql
ALTER TABLE Purchase DROP FOREIGN KEY FK_Purchase_2;
ALTER TABLE Customer RENAME TO Customers;
ALTER TABLE Customers RENAME COLUMN email TO e_mail;
ALTER TABLE Customers ADD COLUMN phone VARCHAR(20);
ALTER TABLE Purchase DROP COLUMN customer;
-- [Warning] Column "Purchase.customer" will be dropped and its data will be lost.
-- sql_server
ALTER TABLE Purchase DROP CONSTRAINT FK_Purchase_2;
EXEC sp_rename N'Customer', N'Customers';
EXEC sp_rename N'Customers.email', N'e_mail', N'COLUMN';
ALTER TABLE Customers ADD phone NVARCHAR(20);
ALTER TABLE Purchase DROP COLUMN customer;
-- [Warning] Column "Purchase.customer" will be dropped and its data will be lost.
-- sqlite
PRAGMA foreign_keys = OFF;
BEGIN TRANSACTION;
ALTER TABLE Customer RENAME TO Customers;
ALTER TABLE Customers RENAME COLUMN email TO e_mail;
ALTER TABLE Customers ADD COLUMN phone TEXT;
CREATE TABLE new_Purchase (
    number INTEGER PRIMARY KEY
);
INSERT INTO new_Purchase (number) SELECT number FROM Purchase;
DROP TABLE Purchase;
ALTER TABLE new_Purchase RENAME TO Purchase;
PRAGMA foreign_key_check;
COMMIT;
PRAGMA foreign_keys = ON;
-- [Warning] Column "Purchase.customer" will be dropped and its data will be lost.
-- [Information] Table "Purchase" will be rebuilt: SQLite cannot change this with ALTER TABLE.
-- oracle
ALTER TABLE Purchase DROP CONSTRAINT FK_Purchase_2;
ALTER TABLE Customer RENAME TO Customers;
ALTER TABLE Customers RENAME COLUMN email TO e_mail;
ALTER TABLE Customers ADD (phone VARCHAR2(20));
ALTER TABLE Purchase DROP COLUMN customer;
-- [Warning] Column "Purchase.customer" will be dropped and its data will be lost.
