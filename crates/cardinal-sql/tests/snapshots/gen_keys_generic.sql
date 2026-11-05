/* Test: */

CREATE TABLE Item (
    a INT,
    b INT,
    c INT,
    e INT,
    UNIQUE (c, e)
);
 
ALTER TABLE Item ADD CONSTRAINT PK_Item PRIMARY KEY (a, b);
 
ALTER TABLE Item ADD CONSTRAINT UQ_C UNIQUE (c);
