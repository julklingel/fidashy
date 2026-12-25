import { call } from './client.ts';

/** Mirrors `categorize/model.rs` and `core/categories.rs` in `src-tauri/src`. */

export interface Category {
	/** Chosen here for new ones. */
	id: string;
	name: string;
	/** They have no subcategories of their own. */
	subcategories: Category[];
}

export interface CategoryList {
	id: string;
	name: string;
	categories: Category[];
}

/** How the rows of a stored table are categorized. */
export interface CategorySetup {
	table: string;
	listId: string;
	/** The columns that say what a row is about. */
	identifying: string[];
	/** The columns that hold the category, the subcategory and who chose them. */
	category: string;
	subcategory: string;
	origin: string;
}

export interface Categories {
	lists: CategoryList[];
	tables: CategorySetup[];
}

export interface Categorization {
	table: string;
	list: CategoryList;
	identifying: string[];
}

/** A stored row. For a linked table, it is in one of the sources. */
export interface RowPlace {
	table: string;
	row: number;
}

export interface RunOutcome {
	categorized: number;
	/** Rows that still have no category. */
	open: number;
}

/** Rows that may need the category that a row was just given. */
export interface SimilarRows {
	/** Identifies the kind of the row. Missing if nothing says what the row is about. */
	pattern: string | null;
	/** The kinds of rows with another category that the user did not choose, the row's own first. */
	groups: SimilarGroup[];
}

export interface SimilarGroup {
	pattern: string;
	/** The text of one of the rows. */
	example: string;
	rows: number;
	/** The categories that the rows have now, if any. */
	current: string | null;
}

export const categories = {
	list: () => call<Categories>('list_categories'),
	save: (categorization: Categorization) => call<void>('save_categories', { categorization }),
	countOpen: (table: string) => call<number>('count_open_rows', { table }),
	run: (table: string) => call<RunOutcome>('categorize_rows', { table }),
	/** Returns the number of rows that lost their category. */
	clearAutomatic: (table: string) => call<number>('clear_automatic_categories', { table }),
	/** `null` removes the category. */
	assign: (place: RowPlace, entryId: string | null) =>
		call<void>('assign_category', { place, entryId }),
	findSimilar: (place: RowPlace, entryId: string) =>
		call<SimilarRows>('find_similar_rows', { place, entryId }),
	/** Returns the number of rows that changed. */
	assignSimilar: (table: string, entryId: string, patterns: string[]) =>
		call<number>('assign_similar_rows', { table, entryId, patterns }),
	remember: (table: string, entryId: string, pattern: string) =>
		call<void>('remember_category', { table, entryId, pattern })
};
