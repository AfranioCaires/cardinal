/* rich.brM3 (logical): */

CREATE TABLE Cliente (
    Codigo INT PRIMARY KEY,
    Nome VARCHAR(80),
    Rua,
    Cidade,
    CPF CHAR(11),
    CNPJ CHAR(14),
    Cliente_TIPO INT
);

CREATE TABLE Pedido (
    Numero INT PRIMARY KEY,
    Data DATE,
    fk_Cliente_Codigo INT
);

CREATE TABLE Produto (
    Codigo INT PRIMARY KEY,
    Descricao
);

CREATE TABLE Funcionario (
    Matricula INT PRIMARY KEY,
    fk_Funcionario_Gerencia_Matricula INT
);

CREATE TABLE Telefone (
    fk_Cliente_Codigo INT,
    Telefone,
    PRIMARY KEY (fk_Cliente_Codigo, Telefone)
);

CREATE TABLE Contem (
    fk_Pedido_Numero INT,
    fk_Produto_Codigo INT,
    Quantidade INT,
    PRIMARY KEY (fk_Pedido_Numero, fk_Produto_Codigo)
);
 
ALTER TABLE Pedido ADD CONSTRAINT FK_Pedido_2
    FOREIGN KEY (fk_Cliente_Codigo)
    REFERENCES Cliente (Codigo)
    ON DELETE CASCADE;
 
ALTER TABLE Funcionario ADD CONSTRAINT FK_Funcionario_2
    FOREIGN KEY (fk_Funcionario_Gerencia_Matricula)
    REFERENCES Funcionario (Matricula)
    ON DELETE SET NULL;
 
ALTER TABLE Telefone ADD CONSTRAINT FK_Telefone_2
    FOREIGN KEY (fk_Cliente_Codigo)
    REFERENCES Cliente (Codigo)
    ON DELETE CASCADE;
 
ALTER TABLE Contem ADD CONSTRAINT FK_Contem_2
    FOREIGN KEY (fk_Pedido_Numero)
    REFERENCES Pedido (Numero)
    ON DELETE CASCADE;
 
ALTER TABLE Contem ADD CONSTRAINT FK_Contem_3
    FOREIGN KEY (fk_Produto_Codigo)
    REFERENCES Produto (Codigo)
    ON DELETE CASCADE;
