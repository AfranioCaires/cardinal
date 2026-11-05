/* Test (PostgreSQL): */

CREATE TABLE Customer (
    code INTEGER PRIMARY KEY,
    name VARCHAR(80)
);
COMMENT ON TABLE Customer IS 'Shop customers';
COMMENT ON COLUMN Customer.name IS 'Customer''s name';

CREATE TABLE Purchase (
    number INTEGER PRIMARY KEY,
    customer INTEGER
);

ALTER TABLE Purchase ADD CONSTRAINT FK_Purchase_2
    FOREIGN KEY (customer)
    REFERENCES Customer (code)
    ON DELETE CASCADE ON UPDATE RESTRICT;
