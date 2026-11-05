/* Test (SQLite): */

-- Customer: Shop customers
-- Customer.name: Customer's name
CREATE TABLE Customer (
    code INTEGER PRIMARY KEY,
    name TEXT
);

CREATE TABLE Purchase (
    number INTEGER PRIMARY KEY,
    customer INTEGER,
    CONSTRAINT FK_Purchase_2 FOREIGN KEY (customer) REFERENCES Customer (code) ON DELETE CASCADE ON UPDATE RESTRICT
);
