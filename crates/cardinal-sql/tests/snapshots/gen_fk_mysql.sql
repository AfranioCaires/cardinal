/* Test (MySQL): */

CREATE TABLE Customer (
    code INT PRIMARY KEY,
    name VARCHAR(80)
);

CREATE TABLE Purchase (
    number INT PRIMARY KEY,
    customer INT
);

ALTER TABLE Purchase ADD CONSTRAINT FK_Purchase_2
    FOREIGN KEY (customer)
    REFERENCES Customer (code)
    ON DELETE CASCADE ON UPDATE RESTRICT;
