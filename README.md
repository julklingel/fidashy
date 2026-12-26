# Fidashy

A desktop app for CSV files. Drop files in, and Fidashy works out their structure, helps you merge
them with each other or with tables you already have, and lets you browse the result. Everything
stays on your computer.

## Development

You need Node.js 22.17 or later, pnpm, Rust 1.95 or later (`rustup update stable`), CMake and
Clang for the AI model (`brew install cmake` on a Mac, where Clang comes with Xcode), and the
[system dependencies of Tauri](https://v2.tauri.app/start/prerequisites/).

```sh
pnpm install
pnpm tauri dev      # run the app
pnpm tauri build    # build an installer
```

The first build compiles DuckDB, Polars and llama.cpp with optimisations and takes a while. Later builds only
compile the app itself.

```sh
pnpm check                      # types and Svelte
pnpm lint                       # formatting (pnpm format fixes it)
pnpm test                       # frontend tests
cd src-tauri && cargo test      # backend tests
cd src-tauri && cargo clippy --all-targets
```

## Architecture

| Part                  | Job                                                         |
| --------------------- | ----------------------------------------------------------- |
| Tauri 2               | Window, file access, commands between interface and backend |
| Polars                | Reads, checks, converts, merges and joins data              |
| DuckDB                | Stores tables and answers paging, sorting and filtering     |
| Svelte 5, SvelteKit 3 | Interface, as a static single-page app                      |
| shadcn-svelte         | Components in `src/lib/components/ui`, yours to change      |

```
CSV → analysis → merge → staged Parquet file → catalog (new table)  → browse
                                             → enrich (existing table)
```

Polars and DuckDB exchange data through Parquet files in the cache folder. That way both can stream
data larger than memory. The folder is emptied on every start.

### Backend: `src-tauri/src`

Each feature is a module with the same parts:

- `controller.rs` has the Tauri commands. They only move work to a background thread and call the
  service.
- `service.rs` has the logic and its tests. It knows nothing about Tauri.
- `model.rs` has the types that cross the boundary to the interface.

| Module       | Job                                                                                                          |
| ------------ | ------------------------------------------------------------------------------------------------------------ |
| `core`       | Database, staging, column types, key matching, duplicates, filters, formulas, linked tables. No feature code |
| `ai`         | Downloads and runs the language model that picks from a list of options or writes in a given form            |
| `analysis`   | Reads a CSV file and finds its layout and column types                                                       |
| `merge`      | Suggests and runs a merge of several files                                                                   |
| `enrich`     | Appends all or only new rows to a table, or matches rows on a key                                            |
| `filter`     | Checks filters and finds values to choose from                                                               |
| `catalog`    | Lists, creates, renames and deletes tables                                                                   |
| `clean`      | Finds and removes duplicate rows of a table                                                                  |
| `structure`  | Stores structures and their tables. Deletes columns and changes their type                                   |
| `calculate`  | Adds calculated columns and tries their formulas                                                             |
| `link`       | Creates linked tables and changes their links                                                                |
| `browse`     | Serves pages of rows, sorted and filtered                                                                    |
| `chart`      | Turns a table into the few points that a chart draws                                                         |
| `dashboard`  | Stores dashboards, their charts and where the cards are                                                      |
| `categorize` | Lists of categories, and which rows are in them                                                              |
| `chat`       | Turns a question about a table into one query, or into a change of the dashboard                             |

Features may use `core`, but not each other.

### Structures

A structure shows some of the tables with the links between them. There can be several, and a table can
be in any number of them, at its own place in each.

- `structure/arrange.rs` stores them in the `structures` schema, which has only the names of the tables.
  Renaming and deleting tables updates it in the same transaction (`core/structures.rs`).
- New tables are in no structure until the user adds them. Only a linked table that was started from a
  structure becomes part of it, and the form then offers the source tables of that structure.
- Files from before there were several structures get one called `Main` with all of their tables.
- `INTERNAL_TABLES` in `core/database.rs` has the tables that the app itself has created next to those of
  the user. They are never listed.

### Linked tables

A linked table shows the rows of several source tables under common columns, such as `cost` in one
shop and `price` in another as `value`. It stores no rows: it is a DuckDB view, so new rows in a
source appear at once and nothing has to be copied.

- The definition lives in the `meta` schema (`core/schema.sql`): sources, columns, and which source
  column fills which linked column. The view is generated from it and never edited by hand.
- Any code that changes the structure of a table calls `linked::sync` in the same transaction. Links
  to deleted columns disappear, types follow, and names are updated. A change that would leave a
  linked table empty fails as a whole.
- Values that do not fit a chosen type are empty in the view, so they can never break it.
- Sources have to be stored tables. Linked tables cannot read from each other, which rules out circles.
- `browse` reads the sources directly, because views have no row ids to page by.

### Calculated columns

A calculated column gets its values from a formula in DAX, such as
`IF([Direction] = "OUT", [Amount] * -1, [Amount])`. That way tables that write the same thing
differently can be lined up before they are linked.

- `core/formula` reads a formula and turns it into one SQL expression. To add a function, add it to the
  list in `functions.rs`, which the interface shows too. Only functions that work on a single row are
  possible, so there is no `SUM` over a column.
- As in DAX, text is compared without regard to case, and an empty value counts as zero or empty text in
  sums and comparisons. Unlike in DAX, a row for which the formula fails is empty, for example when
  dividing by zero, and text only becomes a number with `VALUE`.
- The values are stored in the table like all others, so filters, charts, categories and linked tables
  need no code for them. The formulas are in `meta.calculated_columns`.
- In return, any code that adds rows or changes types calls `calculated::sync` before `linked::sync`, in
  the same transaction. Code that only changes values calls `calculated::refresh` with the names of the
  columns. A change that a formula does not survive fails as a whole.
- Formulas never become part of `ALTER TABLE` or a view, because DuckDB may not be able to open the file
  after a crash then. See `convert` in `core/convert.rs`.
- Imports do not fill calculated columns, even if the file has a column with the same name.

The order of columns on screen and which ones are hidden (`core/layout.rs`) only affects that place. The
table view has one arrangement per table, and all windows with rows behind a chart share another. Those
look like the table view until the user changes them. `Table.columns` always has all columns in stored order, which is also the order of the values in
a row.

### Dashboards and charts

- A chart stores its table and columns by name (`ChartSpec` in `core/charts.rs`), never any data.
  Renaming a table updates its charts in the same transaction. A chart whose table or column is gone
  says so and can be connected again.
- `chart` lets DuckDB aggregate the rows. `chart/axis.rs` limits the points: it
  groups dates by day, month or year, puts numbers into ranges, and keeps the largest names. The
  interface gets at most 2,000 points per line, no matter how large the table is.
- Tables, charts and dashboards share their filters: `core/filters.rs` turns them into SQL, and
  `features/filter` has the form. For columns with up to 50 values, `filter` finds the values to choose
  from.
- Cards, tables and matrices are charts as well, so filters, focus and storage work the same for them.
  `chart/card.rs` finds the number of a card, which can also combine a number per month or per shop.
  `chart/totals.rs` has the rows at the end of a table, and the other rows come from `browse`, page by
  page. `chart/matrix.rs` reads the cells and totals of a matrix,
  and the rows inside its rows (`ChartSpec.detail`), at most 5,000 of them. Only these three can have a median:
  other charts combine groups again for “Other”, and a median of medians would be wrong.
- Periods such as `2025-Q1` or `lastMonth` are filters like all others (`core/periods.rs`), and relative
  ones follow today's date. The date slice of a dashboard becomes such a filter for each chart
  (`Board.limitsOf`). It uses the first column with dates unless the user chose another one. A chart
  with a period of its own keeps that instead.
- Pies and rings also show values below zero, sized by their amount and in red.
- `ChartKind` lists everything that a dashboard can show. A new kind needs its limits in `chart/axis.rs`, its
  rules in `features/chart/spec.ts`, and a component that `ChartPlot` or `ChartView` draws.
- The filters of a dashboard belong to one table each. The interface adds them to the `ChartSpec` of
  every chart with that table (`withFilters`), so the backend treats them like those of the chart.
- Charts load when they scroll into view. `ChartCache` keeps their data until the catalog is refreshed,
  so every change to the database has to call `catalog.refresh()`. Open charts then update.
- A right click on a point opens its rows in a window of their own (`routes/rows`).
  `features/chart/drill.ts` turns the point into filters, so the window is a filtered table. Categories
  can be changed there, also in the sources of a linked table. The window reports that to the main window,
  which tells all others about every change (`catalog/changes.ts`). Changed rows stay in place, even if
  they no longer fit the filters.
- While the pointer rests on a point, `Spotlight` in `features/dashboard` passes the filters of that
  point to the other charts of the same table. `ChartView` reads those rows with a second `ChartFeed`,
  so the whole chart is still there afterwards. A feed reads one chart at a time and skips requests
  that are out of date. `arrangeLike` keeps names and colors in place.
  In a matrix, headers and sums work like points.
- A click keeps the point selected. `Spotlight` has the selections in the order of the clicks, and each
  one narrows the rows of those before it. They are not stored in the database.
- A chart can also be open in a window of its own (`routes/chart`), where `ChartWindow` shows the same
  chart as the card. `features/dashboard/sync.ts` keeps all windows of a dashboard in step: each has its
  own `Spotlight` and sends every change of it to the others, so that they work without the dashboard
  being open. Changes to charts, filters and dates are stored first, and the windows then read them
  again. Only hovering and clicking are possible there, and everything else is changed on the dashboard.
- `features/chart` draws a chart and has its form. `features/dashboard` only arranges cards, and
  `grid.ts` has the rules for that without any interface code.

### Categories

- The result is stored in three ordinary text columns of the table: `Fidashy category`,
  `Fidashy subcategory` and `Categorized by`. Many files already come with a column called
  `Category`, which stays as it is. Filters, charts and linked tables need no code for the results.
  `core/categories.rs` knows which columns these are, and follows renamed and deleted tables and
  columns.
- A category table (`/categories`) has one row per category, with a description and columns for its
  subcategories. It is not a DuckDB table of its own: the entries in `core/categories.sql` have ids, so
  that rows and memory follow a renamed category. Several tables can use the same one.
- The result columns are text and not lists, because DuckDB moves a row to the end of the table when it changes a
  list. Row ids stay the same when text changes, so open views stay valid.
- `categorize/pattern.rs` turns the columns that describe a row into a pattern without dates, months and
  long numbers. Rows with the same pattern are of the same kind.
- `categories.memory` has what the user decided for a pattern. A run only fills in rows without a
  category. Nothing changes a row that is marked as `You`, except the user. The same goes for rows
  marked as `Skipped`, which the user left out when the others of their kind were changed.
- After a choice, the interface asks for rows of the same and of similar kinds (`find_similar`) and
  changes the ones that the user ticks. Two kinds are similar if they share words, and rare words count
  more.
- The user can choose any columns to check these rows by (`Setup.preview`). They have no influence on
  which rows are similar. Until then, the preview shows the columns that describe a row.
- Renaming a category updates the rows of all tables with that list and the filters that use it.
- Changes of values call `catalog.valuesChanged()` instead of `catalog.refresh()`. Charts update as
  well, but the open table keeps its place.

### Local AI

- `categorize/run.rs` asks the model about kinds of rows that nothing is known about, once per kind and
  the largest first. A question has the row, the range of the context columns, and similar kinds from
  the memory as examples. Answers with a chance below 90% are marked `Check`.
- To sort rows, the model never writes text. `ai/helper.rs` compares how likely the label of each
  category is as the next word, so it can only pick a category from the list or none. The labels come
  with the descriptions. Text from the table is read without control tokens.
- `categorize/suggest.rs` lets the model write new categories for the 60 most telling kinds of rows. A
  grammar fixes the form of the text. The suggestions are a draft in the interface until the user saves
  them.
- `calculate/suggest.rs` turns a description into a formula. The model sees the columns with typical
  values (`core/samples.rs`), all functions, and some common formulas. `core/formula/grammar.rs` makes a
  grammar from the functions and columns, so the model cannot make up others. Each formula is tried
  on the first rows, and a mistake goes back to the model, up to three times in all. The user sees the
  result and saves it.
- `link/suggest.rs` pairs columns of a linked table whose names differ. The interface pairs the same names
  before, which also works without the model. Only columns with types that fit can become a pair.
- `ai/catalog.rs` lists the models to choose from, with the address, checksum and memory of each, and
  recommends the largest one that runs well on this computer. All of them read the same kind of request
  (`START` and `ANSWER` in `ai/helper.rs`), so check that before you add one from another family. The user
  can have several, and the chosen one does all the work. Without a graphics chip, only the small ones are
  fast enough to be recommended. Only builds for Macs with an Apple chip use the graphics chip so far.
- The model runs in a helper process: the app starts itself with a special argument and talks to it
  over standard input and output. A crash cannot take the app down, and the memory is free after a run.
  Only a conversation keeps it for a few minutes.
- Tests use a fake `Judge` or `Writer`. To test the real model, download it in the app and run
  `FIDASHY_MODEL=<path of the .gguf file> cargo test the_model -- --ignored --test-threads 1`. Run these
  after a change to what the model reads, because a few words can make the results better or worse.
- The downloads that the user starts are the only network access. A file with another checksum than the
  one in `ai/catalog.rs` is deleted.

### Questions about a table

A dashboard can have a chat (`ChartKind::Chat`) about one table. The model never writes SQL. It picks one
of the actions in `chat/action.rs`, such as `calculate` or `setDates`, and fills in its fields. Free SQL
from a small model runs often but is wrong too often, and nobody would notice.

- `chat/profile.rs` reads the table once after each change: the range of numbers and dates, all values
  of text columns that have at most 40, and typical ones of the others. That is how the model
  finds “external vendors” in a column with categories.
- The grammar in `chat/action.rs` only allows columns and values that exist. Each condition also has to name the
  words of the question that it comes from, and the grammar only offers those. A condition without
  words of its own is dropped.
- `chat/query.rs` turns the action into one aggregating query with the filters that charts use
  (`core/filters.rs`). Only a few numbers or rows leave DuckDB. If a name is not in the table, it looks
  for similar ones instead of answering with zero.
- A question after others is first completed by the model, so that “and in 2025?” becomes a question of its
  own (`completion`). The steps show the result.
- Numbers in an answer come from DuckDB and never from the model. The interface always shows which rows
  count, and the steps and the SQL on request (`ChatSteps`).
- In columns with amounts below zero, those are payments. “Spent” means only them, shown as a positive number.
- The backend changes nothing itself. The interface carries out changes (`ChatHost`), so that they reach other windows and can be
  undone. It asks before it categorizes rows.
- The model reads the description of the table only once (`Reader::remember`), and its process stays for
  five minutes after a question (`Ai::converse`). That makes the next answer several times faster.
- Conversations are kept until the app closes. They are not stored.
- To add an action, add it to `Action`, its rule to `grammar`, and an `Outcome` for `ChatAnswer`. Then run
  `the_model_answers_questions`, which has questions in English and German.

### Duplicates

- Files are checked with Polars before they are saved (`core/duplicates.rs`). Tables that exist already
  are checked with SQL, so that their rows do not have to leave DuckDB (`clean/service.rs`). Both follow
  the same rules: empty values are equal, and a row that is empty in all chosen columns is never a
  duplicate.
- Without chosen columns, neither the result columns of the categories nor calculated columns count. Of
  rows that only differ there, the one that the user categorized stays.
- `clean` writes the table anew without the duplicates, because deleting single rows would leave gaps in
  the row ids. `browse` can page through a table without gaps much faster.

### Frontend: `src/lib`

- `api` has one typed function per command. `api/types.ts` mirrors the Rust models, so change both
  together.
- `features` has a folder per feature. State lives in classes with runes (`*.svelte.ts`) and is
  shared through typed context.
- `components/ui` comes from the shadcn-svelte CLI: `pnpm dlx shadcn-svelte add <name>`.

### Look

- All colors are tokens in `src/app.css`, based on the two greens of the logo. The light one is for
  fills only. Text, borders and small marks use `primary-strong`, which is dark enough to read.
- The opening animation is in `src/app.html`, so that it shows before any script has loaded.
  `features/shell/splash.ts` ends it as soon as the tables are listed.
- `brand` has the logo and the sources of the app icons. Run `pnpm tauri icon` on a 1024 pixel PNG of
  `app-icon.svg`, and take only `icon.icns` from a second run with `app-icon-macos.svg`, which has
  the margin that macOS expects.

### Rules for large data

- Never send a whole table to the interface. Views are opened once and then read in pages.
- Use the lazy API and the helpers in `core/frame.rs`, which run on the streaming engine.
- Keep large results in `$state.raw`, so Svelte does not wrap every value.
- Change tables only inside a transaction on `db.writer()`.

## Coding agents

The skills in `.claude/skills` come from [sveltejs/ai-tools](https://github.com/sveltejs/ai-tools) and
[huntabyte/shadcn-svelte](https://github.com/huntabyte/shadcn-svelte). `npx skills update` refreshes
them.
