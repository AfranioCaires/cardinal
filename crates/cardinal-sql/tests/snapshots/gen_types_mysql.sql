/* Test (MySQL): */

CREATE TABLE Person (
    id INT AUTO_INCREMENT PRIMARY KEY,
    name VARCHAR(80) NOT NULL,
    tax_id CHAR(11) UNIQUE,
    active BOOLEAN,
    balance DECIMAL(19,4),
    price DECIMAL(10,2),
    weight DOUBLE,
    notes TEXT,
    birthday DATE,
    created DATETIME,
    photo BLOB,
    token CHAR(36),
    shape GEOMETRY
);
