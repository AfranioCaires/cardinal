-- generic
CREATE TABLE Item (
    purchase INT,
    seq INT,
    qty INT,
    PRIMARY KEY (purchase, seq)
);
ALTER TABLE Item ADD CONSTRAINT FK_Item_2 FOREIGN KEY (purchase) REFERENCES Purchase (number);
-- postgresql
CREATE TABLE Item (
    purchase INTEGER,
    seq INTEGER,
    qty INTEGER,
    PRIMARY KEY (purchase, seq)
);
ALTER TABLE Item ADD CONSTRAINT FK_Item_2 FOREIGN KEY (purchase) REFERENCES Purchase (number);
-- mysql
CREATE TABLE Item (
    purchase INT,
    seq INT,
    qty INT,
    PRIMARY KEY (purchase, seq)
);
ALTER TABLE Item ADD CONSTRAINT FK_Item_2 FOREIGN KEY (purchase) REFERENCES Purchase (number);
-- sql_server
CREATE TABLE Item (
    purchase INT,
    seq INT,
    qty INT,
    CONSTRAINT PK_Item PRIMARY KEY (purchase, seq)
);
ALTER TABLE Item ADD CONSTRAINT FK_Item_2 FOREIGN KEY (purchase) REFERENCES Purchase (number);
-- sqlite
CREATE TABLE Item (
    purchase INTEGER,
    seq INTEGER,
    qty INTEGER,
    PRIMARY KEY (purchase, seq),
    CONSTRAINT FK_Item_2 FOREIGN KEY (purchase) REFERENCES Purchase (number)
);
-- oracle
CREATE TABLE Item (
    purchase NUMBER(10),
    seq NUMBER(10),
    qty NUMBER(10),
    CONSTRAINT PK_Item PRIMARY KEY (purchase, seq)
);
ALTER TABLE Item ADD CONSTRAINT FK_Item_2 FOREIGN KEY (purchase) REFERENCES Purchase ("number");
