-- generic
ALTER TABLE Customer RENAME COLUMN email TO e_mail;
-- postgresql
ALTER TABLE Customer RENAME COLUMN email TO e_mail;
-- mysql
ALTER TABLE Customer RENAME COLUMN email TO e_mail;
-- sql_server
EXEC sp_rename N'Customer.email', N'e_mail', N'COLUMN';
-- sqlite
ALTER TABLE Customer RENAME COLUMN email TO e_mail;
-- oracle
ALTER TABLE Customer RENAME COLUMN email TO e_mail;
