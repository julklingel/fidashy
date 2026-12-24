import type { ColumnLink, Table } from '#lib/api/index.ts';

/** Compares names like the Rust side does: `Customer ID` and `customer_id` are the same. */
export function normalize(name: string): string {
	return name.replace(/[^\p{L}\p{N}]/gu, '').toLowerCase() || name.toLowerCase();
}

/**
 * Normalized names of columns that exist in more than one table. Linked tables do not count,
 * because they repeat the columns of their sources.
 */
export function sharedColumns(tables: Table[]): Set<string> {
	const seen = new Set<string>();
	const shared = new Set<string>();
	for (const table of tables) {
		if (table.linked) continue;
		for (const name of new Set(table.columns.map((column) => normalize(column.name)))) {
			if (seen.has(name)) shared.add(name);
			seen.add(name);
		}
	}
	return shared;
}

/** Identifies a column across all tables. */
export const columnKey = ({ table, column }: ColumnLink) => JSON.stringify([table, column]);

/**
 * Keys of the columns that belong to `target`, including itself: its source columns, or the linked
 * columns that it fills. Columns without links belong to those with the same name.
 */
export function relatedColumns(tables: Table[], target: ColumnLink): Set<string> {
	const key = columnKey(target);
	const related = new Set<string>();
	for (const { name: table, linked } of tables) {
		for (const { name: column, links } of linked?.columns ?? []) {
			const own = columnKey({ table, column });
			const sources = links.map(columnKey);
			if (own === key) for (const source of sources) related.add(source);
			else if (sources.includes(key)) related.add(own);
		}
	}
	if (related.size === 0) {
		const name = normalize(target.column);
		for (const table of tables.filter((table) => !table.linked)) {
			for (const column of table.columns) {
				if (normalize(column.name) === name) {
					related.add(columnKey({ table: table.name, column: column.name }));
				}
			}
		}
		if (related.size < 2) return new Set();
	}
	return related.add(key);
}
