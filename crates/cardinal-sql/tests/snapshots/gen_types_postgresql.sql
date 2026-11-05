/* Test (PostgreSQL): */

CREATE TABLE Person (
    id SERIAL PRIMARY KEY,
    name VARCHAR(80) NOT NULL,
    tax_id CHAR(11) UNIQUE,
    active BOOLEAN,
    balance NUMERIC(19,4),
    price NUMERIC(10,2),
    weight DOUBLE PRECISION,
    notes TEXT,
    birthday DATE,
    created TIMESTAMP,
    photo BYTEA,
    token UUID,
    shape GEOMETRY
);
