-- Dashboards and their charts. They have their own schema, so they never show up among the user's
-- tables and cannot clash with their names.
--
-- There are no foreign keys: DuckDB still counts rows that the same transaction has deleted, so
-- deleting a dashboard with its charts would fail. `dashboard/service.rs` keeps the two in step.
CREATE SCHEMA IF NOT EXISTS dashboards;

CREATE TABLE IF NOT EXISTS dashboards.dashboards (
    id VARCHAR PRIMARY KEY,
    name VARCHAR NOT NULL,
    -- Limits all charts with dates, as in `core/periods.rs`.
    period VARCHAR
);

CREATE TABLE IF NOT EXISTS dashboards.charts (
    id VARCHAR PRIMARY KEY,
    dashboard_id VARCHAR NOT NULL,
    -- Empty if the title follows from what the chart shows.
    title VARCHAR NOT NULL,
    kind VARCHAR NOT NULL,
    -- The table may be missing. The chart then says so until it is connected again.
    table_name VARCHAR NOT NULL,
    -- Empty for tables and most cards.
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
    filters VARCHAR DEFAULT '[]',
    -- What a table shows: its columns, and the kinds of rows at its end. JSON as well.
    columns VARCHAR DEFAULT '[]',
    summaries VARCHAR DEFAULT '[]',
    category_grain VARCHAR,
    -- How a card combines the values of its x column.
    across VARCHAR,
    -- Whether a matrix ends with totals.
    totals BOOLEAN DEFAULT false,
    -- Splits the rows of a matrix.
    detail_column VARCHAR,
    detail_grain VARCHAR
);

-- Filters for all charts of a dashboard that show the table. There is at most one row for each
-- dashboard and table.
CREATE TABLE IF NOT EXISTS dashboards.table_filters (
    dashboard_id VARCHAR NOT NULL,
    table_name VARCHAR NOT NULL,
    -- JSON, like the filters of a chart.
    filters VARCHAR NOT NULL
);

-- Which dates of a table the period of a dashboard is about, if it is not the first column with
-- dates. Empty if the period does not apply to the table.
CREATE TABLE IF NOT EXISTS dashboards.date_columns (
    dashboard_id VARCHAR NOT NULL,
    table_name VARCHAR NOT NULL,
    column_name VARCHAR NOT NULL
);

-- For files from before charts had filters.
ALTER TABLE dashboards.charts ADD COLUMN IF NOT EXISTS filters VARCHAR DEFAULT '[]';

-- For files from before there were tables on dashboards.
ALTER TABLE dashboards.charts ADD COLUMN IF NOT EXISTS columns VARCHAR DEFAULT '[]';
ALTER TABLE dashboards.charts ADD COLUMN IF NOT EXISTS summaries VARCHAR DEFAULT '[]';

-- For files from before there were matrices.
ALTER TABLE dashboards.charts ADD COLUMN IF NOT EXISTS category_grain VARCHAR;
ALTER TABLE dashboards.charts ADD COLUMN IF NOT EXISTS across VARCHAR;
ALTER TABLE dashboards.charts ADD COLUMN IF NOT EXISTS totals BOOLEAN DEFAULT false;
ALTER TABLE dashboards.charts ADD COLUMN IF NOT EXISTS detail_column VARCHAR;
ALTER TABLE dashboards.charts ADD COLUMN IF NOT EXISTS detail_grain VARCHAR;

-- For files from before dashboards had a period.
ALTER TABLE dashboards.dashboards ADD COLUMN IF NOT EXISTS period VARCHAR;
