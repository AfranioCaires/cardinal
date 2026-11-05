/* Test (PostgreSQL): */

CREATE TABLE Item (
    a INTEGER,
    b INTEGER,
    c INTEGER,
    e INTEGER,
    CONSTRAINT PK_Item PRIMARY KEY (a, b),
    CONSTRAINT UQ_C UNIQUE (c),
    UNIQUE (c, e)
);
