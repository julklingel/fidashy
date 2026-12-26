-- Structures show some of the tables with the links between them. They have their own schema, so
-- they never show up among the user's tables and cannot clash with their names.
--
-- There are no keys: DuckDB still counts rows that the same transaction has deleted, so changing
-- them could fail. `structure/arrange.rs` checks names and tables instead.
CREATE SCHEMA IF NOT EXISTS structures;

CREATE TABLE IF NOT EXISTS structures.structures (
    id VARCHAR NOT NULL,
    name VARCHAR NOT NULL
);

-- The tables that the user has added to a structure. A table can be in several of them.
CREATE TABLE IF NOT EXISTS structures.tables (
    structure_id VARCHAR NOT NULL,
    table_name VARCHAR NOT NULL,
    -- Where the user put the table. Empty until something in the structure was moved.
    x DOUBLE,
    y DOUBLE
);
