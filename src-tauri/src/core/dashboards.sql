-- Dashboards and their charts. They have their own schema, so they never show up among the user's
-- tables and cannot clash with their names.
--
-- There are no foreign keys: DuckDB still counts rows that the same transaction has deleted, so
-- deleting a dashboard with its charts would fail. `dashboard/service.rs` keeps the two in step.
CREATE SCHEMA IF NOT EXISTS dashboards;

CREATE TABLE IF NOT EXISTS dashboards.dashboards (
    id VARCHAR PRIMARY KEY,
    name VARCHAR NOT NULL
);

CREATE TABLE IF NOT EXISTS dashboards.charts (
    id VARCHAR PRIMARY KEY,
    dashboard_id VARCHAR NOT NULL,
    -- Empty if the title follows from what the chart shows.
    title VARCHAR NOT NULL,
    kind VARCHAR NOT NULL,
    -- The table may be missing. The chart then says so until it is connected again.
    table_name VARCHAR NOT NULL,
    x_column VARCHAR NOT NULL,
    grain VARCHAR,
    aggregate VARCHAR NOT NULL,
    y_column VARCHAR,
    category_column VARCHAR,
    -- Place on the grid of the dashboard, in cells.
    x INTEGER NOT NULL,
    y INTEGER NOT NULL,
    width INTEGER NOT NULL,
    height INTEGER NOT NULL,
    -- Always read and written as a whole, as JSON.
    filters VARCHAR DEFAULT '[]'
);

-- For files from before charts had filters.
ALTER TABLE dashboards.charts ADD COLUMN IF NOT EXISTS filters VARCHAR DEFAULT '[]';
