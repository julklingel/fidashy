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
	columns: Column[];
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

export type FilterOperator =
	'contains' | 'equals' | 'notEquals' | 'greaterThan' | 'lessThan' | 'isEmpty' | 'isNotEmpty';

export interface Filter {
	column: string;
	operator: FilterOperator;
	value: string;
}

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
