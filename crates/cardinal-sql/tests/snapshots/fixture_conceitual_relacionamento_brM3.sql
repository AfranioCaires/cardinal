/* conceitual_relacionamento.brM3 (logical): */

CREATE TABLE Peca (
    Codigo PRIMARY KEY,
    Descricao,
    Preco
);

CREATE TABLE Composicao (
    fk_Peca_Codigo_A,
    fk_Peca_Codigo_B,
    PRIMARY KEY (fk_Peca_Codigo_A, fk_Peca_Codigo_B)
);
 
ALTER TABLE Composicao ADD CONSTRAINT FK_Composicao_2
    FOREIGN KEY (fk_Peca_Codigo_A)
    REFERENCES Peca (Codigo)
    ON DELETE CASCADE;
 
ALTER TABLE Composicao ADD CONSTRAINT FK_Composicao_3
    FOREIGN KEY (fk_Peca_Codigo_B)
    REFERENCES Peca (Codigo)
    ON DELETE CASCADE;
