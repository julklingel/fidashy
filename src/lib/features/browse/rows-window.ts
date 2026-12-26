import { resolve } from '$app/paths';
import type { Filter } from '#lib/api/index.ts';
import { openWindow } from '#lib/window.ts';

/** Rows of a table to show in a window of their own. */
export interface RowSelection {
	/** What the rows have in common, like “Rome, Jan 2024”. */
	name: string;
	table: string;
	filters: Filter[];
}

/** Opens a window. The capability `rows` in `src-tauri` belongs to the labels that start like this. */
export function openRowsWindow({ name, table, filters }: RowSelection): Promise<void> {
	const query = new URLSearchParams({ name, table, filters: JSON.stringify(filters) });
	return openWindow({
		label: `rows-${crypto.randomUUID()}`,
		url: `${resolve('/rows')}?${query}`,
		title: `${name} – ${table}`,
		width: 1000,
		height: 640,
		minWidth: 480,
		minHeight: 320
	});
}

/** Reads what `openRowsWindow` put into the address. */
export function selectionOf(query: Pick<URLSearchParams, 'get'>): RowSelection {
	return {
		name: query.get('name') ?? '',
		table: query.get('table') ?? '',
		filters: JSON.parse(query.get('filters') ?? '[]') as Filter[]
	};
}
