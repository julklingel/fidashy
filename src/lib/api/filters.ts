import { call } from './client.ts';

/** Mirrors `core/filters.rs` and `filter` in `src-tauri/src`. */

export type FilterOperator =
	| 'contains'
	| 'equals'
	| 'notEquals'
	| 'greaterThan'
	| 'lessThan'
	| 'atLeast'
	/** In a period, see `Period`. */
	| 'during'
	| 'isEmpty'
	| 'isNotEmpty';

/**
 * A period as `core/periods.rs` reads it: `2025`, `2025-Q1`, `2025-03`, the days from
 * `2025-01-15/2025-06-30`, or a relative one such as `lastMonth`.
 */
export type Period = string;

export interface Filter {
	column: string;
	operator: FilterOperator;
	/** Alternatives. Empty if the operator needs no value. */
	values: string[];
}

export const filters = {
	/** Fails with a message for the user if the table cannot be filtered like this. */
	check: (table: string, filters: Filter[]) => call<void>('check_filters', { table, filters }),
	/** The values of a column, or null if there are too many to choose from. */
	choices: (table: string, column: string) =>
		call<string[] | null>('filter_choices', { table, column })
};
