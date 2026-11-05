-- generic
ALTER TABLE Purchase DROP CONSTRAINT FK_Purchase_2;
ALTER TABLE Customer ALTER COLUMN code SET DATA TYPE BIGINT;
ALTER TABLE Purchase ALTER COLUMN customer SET DATA TYPE BIGINT;
ALTER TABLE Purchase ADD CONSTRAINT FK_Purchase_2 FOREIGN KEY (customer) REFERENCES Customer (code) ON DELETE CASCADE;
-- postgresql
ALTER TABLE Purchase DROP CONSTRAINT FK_Purchase_2;
ALTER TABLE Customer ALTER COLUMN code TYPE BIGINT;
ALTER TABLE Purchase ALTER COLUMN customer TYPE BIGINT;
ALTER TABLE Purchase ADD CONSTRAINT FK_Purchase_2 FOREIGN KEY (customer) REFERENCES Customer (code) ON DELETE CASCADE;
-- mysql
ALTER TABLE Purchase DROP FOREIGN KEY FK_Purchase_2;
ALTER TABLE Customer MODIFY COLUMN code BIGINT;
ALTER TABLE Purchase MODIFY COLUMN customer BIGINT;
ALTER TABLE Purchase ADD CONSTRAINT FK_Purchase_2 FOREIGN KEY (customer) REFERENCES Customer (code) ON DELETE CASCADE;
-- sql_server
ALTER TABLE Purchase DROP CONSTRAINT FK_Purchase_2;
ALTER TABLE Customer DROP CONSTRAINT PK_Customer;
ALTER TABLE Customer ALTER COLUMN code BIGINT NOT NULL;
ALTER TABLE Purchase ALTER COLUMN customer BIGINT NULL;
ALTER TABLE Customer ADD CONSTRAINT PK_Customer PRIMARY KEY (code);
ALTER TABLE Purchase ADD CONSTRAINT FK_Purchase_2 FOREIGN KEY (customer) REFERENCES Customer (code) ON DELETE CASCADE;
-- sqlite
-- [Information] In SQLite, the new type of "Customer.code" has the same affinity; nothing to change.
-- [Information] In SQLite, the new type of "Purchase.customer" has the same affinity; nothing to change.
-- oracle
ALTER TABLE Purchase DROP CONSTRAINT FK_Purchase_2;
ALTER TABLE Customer MODIFY (code NUMBER(19));
ALTER TABLE Purchase MODIFY (customer NUMBER(19));
ALTER TABLE Purchase ADD CONSTRAINT FK_Purchase_2 FOREIGN KEY (customer) REFERENCES Customer (code) ON DELETE CASCADE;
