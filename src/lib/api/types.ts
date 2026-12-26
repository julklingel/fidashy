import type { Filter } from './filters.ts';

/** Mirrors the serialized models in `src-tauri/src`. Keep both sides in step. */

export type ColumnType = 'text' | 'integer' | 'decimal' | 'boolean' | 'date' | 'timestamp';

/** A row as display text, in column order. `null` is an empty value. */
export type Row = (string | null)[];

export interface Column {
	name: string;
	type: ColumnType;
}

// catalog

export interface Table {
	name: string;
	rowCount: number;
	columns: TableColumn[];
	/** The order in which the table view shows the columns. Missing ones come last. */
	layout: ColumnPlace[];
	/** The same for windows with the rows behind a chart. Empty if they look like the table view. */
	rowsLayout: ColumnPlace[];
	/** Where the columns come from, if this is a linked table. */
	linked: LinkedTable | null;
}

export interface TableColumn extends Column {
	/** How the values are worked out. Only calculated columns have one. */
	formula?: string;
}

/** Where columns are shown. Each place has an arrangement of its own. */
export type LayoutPlace = 'table' | 'rows';

export interface ColumnPlace {
	column: string;
	hidden: boolean;
}

/** Distance from the top left corner of a structure, in pixels. */
export interface Position {
	x: number;
	y: number;
}

export interface NewTable {
	datasetId: string;
	name: string;
	/** Leaves out rows that repeat an earlier one. */
	onlyNew: boolean;
	/** Columns that decide whether two rows are the same. All of them if missing. */
	compare?: string[];
}

export interface SavedRows {
	rowsAdded: number;
	rowsSkipped: number;
}

// core/linked, link

/** Two columns of a linked table that belong together, as positions in its definition. */
export interface ColumnMatch {
	/** This one goes away. */
	from: number;
	/** This one gets its source columns. */
	into: number;
}

/** Shows the rows of its source tables under common columns. */
export interface LinkedTable {
	/** The rows appear in this order. */
	sources: string[];
	columns: LinkedColumn[];
}

export interface LinkedColumn {
	name: string;
	/** Follows the source columns if missing. */
	type: ColumnType | null;
	/** At most one per source. Rows of other sources are empty in this column. */
	links: ColumnLink[];
}

export interface ColumnLink {
	table: string;
	column: string;
}

// core/convert, structure

/** How text is written that should become a number or a date. */
export type Format =
	'standard' | 'decimalComma' | 'dayMonthDots' | 'dayMonthSlashes' | 'monthDaySlashes';

export interface TypeChange {
	table: string;
	column: string;
	/** Missing if a linked column should follow its source columns. */
	type: ColumnType | null;
	format?: Format;
}

/** What a change of type would do to the values. */
export interface TypeCheck {
	/** Values that are not empty. */
	values: number;
	/** One entry for each way the values could be read, the best one first. */
	outcomes: TypeOutcome[];
}

export interface TypeOutcome {
	format: Format;
	/** Values that do not fit the type and become empty. */
	lost: number;
	lostExample: string | null;
	/** Values that are kept, but not exactly, such as rounded numbers. */
	changed: number;
	changedExample: string | null;
	/** Dates with a two-digit year, which are read as 1969 to 2068. */
	shortYears: number;
}

// core/staging, analysis

export interface DatasetColumn extends Column {
	emptyCount: number;
	/** Estimated. */
	distinctCount: number;
	likelyKey: boolean;
}

export interface Dataset {
	id: string;
	name: string;
	rowCount: number;
	columns: DatasetColumn[];
	preview: Row[];
}

export interface Analysis extends Dataset {
	path: string;
	sizeBytes: number;
	delimiter: string;
	hasHeader: boolean;
	encoding: string;
}

// core/duplicates

/** What leaving out duplicates would do. The last three add up to `rows`. */
export interface DuplicateCheck {
	rows: number;
	newRows: number;
	alreadyInTable: number;
	repeatedInDataset: number;
}

// clean

/** Which of the rows that are the same stays. */
export type KeptRow = 'first' | 'last';

export interface DuplicatesPlan {
	table: string;
	/** Columns that decide whether two rows are the same. All but those with categories if missing. */
	compare?: string[];
	keep: KeptRow;
}

export interface DuplicateRows {
	rows: number;
	/** How many of them are deleted. */
	removed: number;
	/** The first few sets of rows that are the same. */
	examples: DuplicateSet[];
}

export interface DuplicateSet {
	removed: number;
	/** The row that stays comes first, then a few of the others. */
	rows: Row[];
}

// core/matching

export interface KeyCandidate {
	left: string;
	right: string;
	overlap: number;
	unique: boolean;
}

export interface JoinCheck {
	leftRows: number;
	matchedLeftRows: number;
	rightRows: number;
	unmatchedRightRows: number;
	repeatedRightKeys: number;
	joinedRows: number;
}

// merge

export type MergeStrategy = 'stack' | 'join' | 'separate';
export type StackColumns = 'all' | 'shared';
export type JoinRows = 'base' | 'matched' | 'all';

export interface JoinStep {
	datasetId: string;
	baseKey: string;
	key: string;
}

export type MergePlan =
	| {
			strategy: 'stack';
			datasetIds: string[];
			columns: StackColumns;
			addSource: boolean;
			dropDuplicates: boolean;
	  }
	| { strategy: 'join'; baseId: string; joins: JoinStep[]; rows: JoinRows };

export interface MergeSuggestion {
	strategy: MergeStrategy;
	sharedColumns: string[];
	baseId: string;
	links: { datasetId: string; keys: KeyCandidate[] }[];
}

export type StepCheck = JoinCheck & { datasetId: string };

// enrich

/** Sent before each table that is compared with a dataset. */
export interface MatchProgress {
	table: string;
	done: number;
	total: number;
}

export interface SharedColumn {
	tableColumn: string;
	datasetColumn: string;
	tableType: ColumnType;
	combinedType: ColumnType;
}

export interface TableMatch {
	table: string;
	sharedColumns: SharedColumn[];
	newColumns: string[];
	keys: KeyCandidate[];
	suggestion: 'none' | 'append' | 'enrich';
}

export interface AppendPlan {
	datasetId: string;
	table: string;
	onlyNew: boolean;
	/** Table columns that decide whether two rows are the same. All shared columns if missing. */
	compare?: string[];
}

export type SharedValues = 'keep' | 'fillEmpty' | 'overwrite';

export interface EnrichPlan {
	datasetId: string;
	table: string;
	tableKey: string;
	datasetKey: string;
	newColumns: string[];
	sharedValues: SharedValues;
	addUnmatched: boolean;
}

export interface EnrichOutcome extends SavedRows {
	table: string;
	rowCount: number;
	columnsAdded: number;
}

// browse

export interface Sort {
	column: string;
	descending: boolean;
}

export interface Query {
	table: string;
	sort: Sort | null;
	filters: Filter[];
}

export interface View {
	id: string;
	rowCount: number;
}
