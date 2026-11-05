/* Test (PostgreSQL): */

CREATE TABLE Customer (
    code INTEGER PRIMARY KEY,
    name VARCHAR(80)
);

CREATE TABLE Purchase (
    number INTEGER PRIMARY KEY,
    customer INTEGER
);

ALTER TABLE Purchase ADD CONSTRAINT FK_Purchase_2
    FOREIGN KEY (customer)
    REFERENCES Customer (code)
    ON DELETE CASCADE ON UPDATE RESTRICT;
