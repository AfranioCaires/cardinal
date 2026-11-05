/* Test (SQLite): */

PRAGMA foreign_keys = OFF;
DROP TABLE IF EXISTS Purchase;
DROP TABLE IF EXISTS Customer;
PRAGMA foreign_keys = ON;

CREATE TABLE Customer (
    code INTEGER PRIMARY KEY,
    name TEXT
);

CREATE TABLE Purchase (
    number INTEGER PRIMARY KEY,
    customer INTEGER,
    CONSTRAINT FK_Purchase_2 FOREIGN KEY (customer) REFERENCES Customer (code) ON DELETE CASCADE ON UPDATE RESTRICT
);
