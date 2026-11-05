/* Test (SQLite): */

CREATE TABLE Person (
    id INTEGER PRIMARY KEY AUTOINCREMENT,
    name TEXT NOT NULL,
    tax_id TEXT UNIQUE,
    active INTEGER,
    balance NUMERIC,
    price NUMERIC,
    weight REAL,
    notes TEXT,
    birthday TEXT,
    created TEXT,
    photo BLOB,
    token TEXT,
    shape GEOMETRY
);
