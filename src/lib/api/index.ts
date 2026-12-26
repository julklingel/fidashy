import { Channel } from '@tauri-apps/api/core';
import { call } from './client.ts';
import type { RowPlace } from './categories.ts';
import type {
	Analysis,
	AppendPlan,
	ColumnMatch,
	ColumnPlace,
	Dataset,
	DuplicateCheck,
	DuplicateRows,
	DuplicatesPlan,
	EnrichOutcome,
	EnrichPlan,
	JoinCheck,
	JoinStep,
	LinkedTable,
	MatchProgress,
	MergePlan,
	MergeSuggestion,
	NewTable,
	Query,
	Row,
	SavedRows,
	StepCheck,
	Table,
	TableMatch,
	TablePosition,
	TypeChange,
	TypeCheck,
	View
} from './types.ts';

export * from './ai.ts';
export * from './calculate.ts';
export * from './categories.ts';
export * from './dashboards.ts';
export * from './filters.ts';
export * from './types.ts';
export { ApiError, messageOf } from './client.ts';

export const analysis = {
	analyzeFile: (path: string, hasHeader?: boolean) =>
		call<Analysis>('analyze_file', { path, hasHeader }),
	checkDuplicates: (datasetId: string, compare?: string[]) =>
		call<DuplicateCheck>('check_duplicates', { datasetId, compare }),
	discard: (ids: string[]) => call<void>('discard_datasets', { ids })
};

export const merge = {
	suggest: (datasetIds: string[], baseId?: string) =>
		call<MergeSuggestion>('suggest_merge', { datasetIds, baseId }),
	check: (baseId: string, joins: JoinStep[]) => call<StepCheck[]>('check_merge', { baseId, joins }),
	run: (plan: MergePlan, name: string) => call<Dataset>('merge_datasets', { plan, name })
};

export const enrich = {
	matchTables: (datasetId: string, onProgress: (progress: MatchProgress) => void) =>
		call<TableMatch[]>('match_tables', { datasetId, onProgress: new Channel(onProgress) }),
	check: (datasetId: string, table: string, tableKey: string, datasetKey: string) =>
		call<JoinCheck>('check_enrich', { datasetId, table, tableKey, datasetKey }),
	checkAppend: (plan: AppendPlan) => call<DuplicateCheck>('check_append', { plan }),
	append: (plan: AppendPlan) => call<EnrichOutcome>('append_to_table', { plan }),
	run: (plan: EnrichPlan) => call<EnrichOutcome>('enrich_table', { plan })
};

export const catalog = {
	list: () => call<Table[]>('list_tables'),
	create: (table: NewTable) => call<SavedRows>('create_table', { table }),
	rename: (from: string, to: string) => call<void>('rename_table', { from, to }),
	drop: (name: string) => call<void>('drop_table', { name }),
	savePositions: (tables: TablePosition[]) => call<void>('save_positions', { tables }),
	resetPositions: () => call<void>('reset_positions'),
	saveLayout: (table: string, columns: ColumnPlace[]) =>
		call<void>('save_layout', { table, columns })
};

export const link = {
	/** Returns the name of the new table. */
	create: (name: string, definition: LinkedTable) =>
		call<string>('create_linked_table', { name, definition }),
	update: (name: string, definition: LinkedTable) =>
		call<void>('update_linked_table', { name, definition }),
	/**
	 * Lets the AI model find columns with different names that belong together. Returns `null` if it
	 * was stopped.
	 */
	suggest: (definition: LinkedTable) => call<ColumnMatch[] | null>('suggest_links', { definition })
};

export const clean = {
	/** Shows what `removeDuplicates` would do. */
	findDuplicates: (plan: DuplicatesPlan) => call<DuplicateRows>('find_duplicates', { plan }),
	/** Returns the number of deleted rows. */
	removeDuplicates: (plan: DuplicatesPlan) => call<number>('remove_duplicates', { plan })
};

export const structure = {
	dropColumn: (table: string, column: string) => call<void>('drop_column', { table, column }),
	checkType: (change: TypeChange) => call<TypeCheck>('check_column_type', { change }),
	changeType: (change: TypeChange) => call<void>('change_column_type', { change })
};

export const browse = {
	open: (query: Query) => call<View>('open_view', { query }),
	fetchRows: (viewId: string, offset: number, limit: number) =>
		call<Row[]>('fetch_rows', { viewId, offset, limit }),
	/** Finds the stored row at a position of a view. */
	locateRow: (viewId: string, position: number) =>
		call<RowPlace>('locate_row', { viewId, position }),
	close: (viewId: string) => call<void>('close_view', { viewId })
};
