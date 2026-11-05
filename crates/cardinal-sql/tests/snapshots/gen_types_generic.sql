/* Test: */

CREATE TABLE Person (
    id SERIAL PRIMARY KEY,
    name VARCHAR(80) NOT NULL,
    tax_id CHAR(11) UNIQUE,
    active BOOLEAN,
    balance MONEY,
    price DECIMAL(10,2),
    weight FLOAT,
    notes TEXT,
    birthday DATE,
    created DATETIME,
    photo BLOB,
    token UUID,
    shape GEOMETRY
);
