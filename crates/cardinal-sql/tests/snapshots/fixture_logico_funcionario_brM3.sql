/* logico_funcionario.brM3: */

CREATE TABLE Dependente (
    ID_RESPONSAVEL INT,
    NOME VACHAR2(80)
);

CREATE TABLE Funcionário (
    ID INT PRIMARY KEY,
    NOME VACHAR2(80)
);
 
ALTER TABLE Dependente ADD CONSTRAINT FK_Dependente_1
    FOREIGN KEY (ID_RESPONSAVEL)
    REFERENCES Funcionário (ID);
