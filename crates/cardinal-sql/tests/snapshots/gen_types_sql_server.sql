/* Test (SQL Server): */

CREATE TABLE Person (
    id INT IDENTITY(1,1) CONSTRAINT PK_Person PRIMARY KEY,
    name NVARCHAR(80) NOT NULL,
    tax_id NCHAR(11) CONSTRAINT UQ_Person_tax_id UNIQUE,
    active BIT,
    balance MONEY,
    price DECIMAL(10,2),
    weight FLOAT,
    notes NVARCHAR(MAX),
    birthday DATE,
    created DATETIME2,
    photo VARBINARY(MAX),
    token UNIQUEIDENTIFIER,
    shape GEOMETRY
);
