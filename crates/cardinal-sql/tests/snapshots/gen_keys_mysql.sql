/* Test (MySQL): */

CREATE TABLE Item (
    a INT,
    b INT,
    c INT,
    e INT,
    CONSTRAINT PK_Item PRIMARY KEY (a, b),
    CONSTRAINT UQ_C UNIQUE (c),
    UNIQUE (c, e)
);
