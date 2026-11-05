/* Test (Oracle): */

DROP TABLE Purchase CASCADE CONSTRAINTS;
DROP TABLE Customer CASCADE CONSTRAINTS;

CREATE TABLE Customer (
    code NUMBER(10) CONSTRAINT PK_Customer PRIMARY KEY,
    name VARCHAR2(80)
);

CREATE TABLE Purchase (
    "number" NUMBER(10) CONSTRAINT PK_Purchase PRIMARY KEY,
    customer NUMBER(10)
);

ALTER TABLE Purchase ADD CONSTRAINT FK_Purchase_2
    FOREIGN KEY (customer)
    REFERENCES Customer (code)
    ON DELETE CASCADE;
