/* Test (SQL Server): */

CREATE TABLE Item (
    a INT,
    b INT,
    c INT,
    e INT,
    CONSTRAINT PK_Item PRIMARY KEY (a, b),
    CONSTRAINT UQ_C UNIQUE (c),
    CONSTRAINT UQ_Item_c_e UNIQUE (c, e)
);
