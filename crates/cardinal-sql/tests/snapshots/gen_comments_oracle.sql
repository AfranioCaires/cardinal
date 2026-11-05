/* Test (Oracle): */

CREATE TABLE Customer (
    code NUMBER(10) CONSTRAINT PK_Customer PRIMARY KEY,
    name VARCHAR2(80)
);
COMMENT ON TABLE Customer IS 'Shop customers';
COMMENT ON COLUMN Customer.name IS 'Customer''s name';

CREATE TABLE Purchase (
    "number" NUMBER(10) CONSTRAINT PK_Purchase PRIMARY KEY,
    customer NUMBER(10)
);

ALTER TABLE Purchase ADD CONSTRAINT FK_Purchase_2
    FOREIGN KEY (customer)
    REFERENCES Customer (code)
    ON DELETE CASCADE;
