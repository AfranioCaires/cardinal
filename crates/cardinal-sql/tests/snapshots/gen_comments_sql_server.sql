/* Test (SQL Server): */

CREATE TABLE Customer (
    code INT CONSTRAINT PK_Customer PRIMARY KEY,
    name NVARCHAR(80)
);
EXEC sp_addextendedproperty @name = N'MS_Description', @value = N'Shop customers', @level0type = N'SCHEMA', @level0name = N'dbo', @level1type = N'TABLE', @level1name = N'Customer';
EXEC sp_addextendedproperty @name = N'MS_Description', @value = N'Customer''s name', @level0type = N'SCHEMA', @level0name = N'dbo', @level1type = N'TABLE', @level1name = N'Customer', @level2type = N'COLUMN', @level2name = N'name';

CREATE TABLE Purchase (
    number INT CONSTRAINT PK_Purchase PRIMARY KEY,
    customer INT
);

ALTER TABLE Purchase ADD CONSTRAINT FK_Purchase_2
    FOREIGN KEY (customer)
    REFERENCES Customer (code)
    ON DELETE CASCADE ON UPDATE NO ACTION;
