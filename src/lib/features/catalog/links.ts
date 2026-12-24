import type { Table } from '#lib/api/index.ts';

/** Compares names like the Rust side does: `Customer ID` and `customer_id` are the same. */
export function normalize(name: string): string {
	return name.replace(/[^\p{L}\p{N}]/gu, '').toLowerCase() || name.toLowerCase();
}

/** Normalized names of columns that exist in more than one table. */
export function sharedColumns(tables: Table[]): Set<string> {
	const seen = new Set<string>();
	const shared = new Set<string>();
	for (const table of tables) {
		for (const name of new Set(table.columns.map((column) => normalize(column.name)))) {
			if (seen.has(name)) shared.add(name);
			seen.add(name);
		}
	}
	return shared;
}
