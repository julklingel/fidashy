import { Channel } from '@tauri-apps/api/core';
import { call } from './client.ts';
import type {
	Analysis,
	AppendPlan,
	Dataset,
	DuplicateCheck,
	EnrichOutcome,
	EnrichPlan,
	JoinCheck,
	JoinStep,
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
	View
} from './types.ts';

export * from './dashboards.ts';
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
	drop: (name: string) => call<void>('drop_table', { name })
};

export const browse = {
	open: (query: Query) => call<View>('open_view', { query }),
	fetchRows: (viewId: string, offset: number, limit: number) =>
		call<Row[]>('fetch_rows', { viewId, offset, limit }),
	close: (viewId: string) => call<void>('close_view', { viewId })
};
