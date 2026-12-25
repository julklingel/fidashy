-- What Fidashy remembers about the user's tables. It has its own schema, so it never shows up
-- among them and cannot clash with their names. The schema must not be called like the database
-- file, because DuckDB could not tell the two apart.
--
-- There are no foreign keys: DuckDB still counts rows that the same transaction has deleted, so
-- replacing a definition would fail. `core/linked.rs` is the only code that writes the `linked_`
-- and `column_links` tables, always as a whole and in one transaction.
CREATE SCHEMA IF NOT EXISTS meta;

CREATE TABLE IF NOT EXISTS meta.linked_tables (
    id VARCHAR PRIMARY KEY,
    -- Name of the view in `main`.
    name VARCHAR NOT NULL
);

-- The tables that a linked table reads from.
CREATE TABLE IF NOT EXISTS meta.linked_sources (
    linked_id VARCHAR NOT NULL,
    position INTEGER NOT NULL,
    table_name VARCHAR NOT NULL,
    PRIMARY KEY (linked_id, position)
);

CREATE TABLE IF NOT EXISTS meta.linked_columns (
    linked_id VARCHAR NOT NULL,
    position INTEGER NOT NULL,
    name VARCHAR NOT NULL,
    -- Empty if the type follows the source columns.
    type VARCHAR,
    PRIMARY KEY (linked_id, position)
);

-- Which source column fills which linked column. The key allows one per source.
CREATE TABLE IF NOT EXISTS meta.column_links (
    linked_id VARCHAR NOT NULL,
    column_position INTEGER NOT NULL,
    source_position INTEGER NOT NULL,
    source_column VARCHAR NOT NULL,
    PRIMARY KEY (linked_id, column_position, source_position)
);

-- Where the user put a table in the structure view.
CREATE TABLE IF NOT EXISTS meta.table_positions (
    table_name VARCHAR PRIMARY KEY,
    x DOUBLE NOT NULL,
    y DOUBLE NOT NULL
);
