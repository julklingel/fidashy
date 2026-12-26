-- Categories of rows. They have their own schema for the same reason as dashboards, and no foreign
-- keys either. The categories of the rows themselves are ordinary text columns of the user's tables,
-- so filters, charts and linked tables work with them.
CREATE SCHEMA IF NOT EXISTS categories;

-- Several tables can share a list, and then also what was learned with it.
CREATE TABLE IF NOT EXISTS categories.lists (
    id VARCHAR PRIMARY KEY,
    name VARCHAR NOT NULL
);

CREATE TABLE IF NOT EXISTS categories.entries (
    id VARCHAR PRIMARY KEY,
    list_id VARCHAR NOT NULL,
    -- Only subcategories have one. There are no further levels.
    parent_id VARCHAR,
    position INTEGER NOT NULL,
    name VARCHAR NOT NULL,
    -- Says what belongs into a category, for the user and for the AI model.
    description VARCHAR DEFAULT ''
);

-- For files from before categories had a description.
ALTER TABLE categories.entries ADD COLUMN IF NOT EXISTS description VARCHAR DEFAULT '';

-- The tables whose rows have categories. `core/categories.rs` keeps this in step with the tables.
CREATE TABLE IF NOT EXISTS categories.tables (
    table_name VARCHAR PRIMARY KEY,
    list_id VARCHAR NOT NULL,
    -- The columns that hold the result.
    category_column VARCHAR NOT NULL,
    subcategory_column VARCHAR NOT NULL,
    origin_column VARCHAR NOT NULL
);

-- The columns that say what a row is about.
CREATE TABLE IF NOT EXISTS categories.identifying_columns (
    table_name VARCHAR NOT NULL,
    position INTEGER NOT NULL,
    column_name VARCHAR NOT NULL,
    PRIMARY KEY (table_name, position)
);

-- More columns that help the AI model, such as the amount.
CREATE TABLE IF NOT EXISTS categories.context_columns (
    table_name VARCHAR NOT NULL,
    position INTEGER NOT NULL,
    column_name VARCHAR NOT NULL,
    PRIMARY KEY (table_name, position)
);

-- The columns that the user wants to see of similar rows. Without any, those are the identifying ones.
CREATE TABLE IF NOT EXISTS categories.preview_columns (
    table_name VARCHAR NOT NULL,
    position INTEGER NOT NULL,
    column_name VARCHAR NOT NULL,
    PRIMARY KEY (table_name, position)
);

-- What the user decided for a kind of row, see `categorize/pattern.rs`.
CREATE TABLE IF NOT EXISTS categories.memory (
    list_id VARCHAR NOT NULL,
    pattern VARCHAR NOT NULL,
    -- A category or a subcategory.
    entry_id VARCHAR NOT NULL,
    PRIMARY KEY (list_id, pattern)
);
