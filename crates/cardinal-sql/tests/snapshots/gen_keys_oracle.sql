/* Test (Oracle): */

CREATE TABLE Item (
    a NUMBER(10),
    b NUMBER(10),
    c NUMBER(10),
    e NUMBER(10),
    CONSTRAINT PK_Item PRIMARY KEY (a, b),
    CONSTRAINT UQ_C UNIQUE (c),
    CONSTRAINT UQ_Item_c_e UNIQUE (c, e)
);
