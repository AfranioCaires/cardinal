/* Test (SQL Server): */

DROP TABLE IF EXISTS Purchase;
DROP TABLE IF EXISTS Customer;

CREATE TABLE Customer (
    code INT CONSTRAINT PK_Customer PRIMARY KEY,
    name NVARCHAR(80)
);

CREATE TABLE Purchase (
    number INT CONSTRAINT PK_Purchase PRIMARY KEY,
    customer INT
);

ALTER TABLE Purchase ADD CONSTRAINT FK_Purchase_2
    FOREIGN KEY (customer)
    REFERENCES Customer (code)
    ON DELETE CASCADE ON UPDATE NO ACTION;
