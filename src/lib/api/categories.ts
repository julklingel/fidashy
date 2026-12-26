import { Channel } from '@tauri-apps/api/core';
import { call } from './client.ts';
import type { Row } from './types.ts';

/** Mirrors `categorize/model.rs` and `core/categories.rs` in `src-tauri/src`. */

export interface Category {
	/** Chosen here for new ones. */
	id: string;
	name: string;
	/** Says what belongs there. Subcategories have none. */
	description: string;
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
	/** More columns that help the AI model, such as the amount. */
	context: string[];
	/** The columns that hold the category, the subcategory and who chose them. */
	category: string;
	subcategory: string;
	origin: string;
}

export interface Categories {
	lists: CategoryList[];
	tables: CategorySetup[];
}

/** Which list a table uses, and which of its columns say what a row is about. */
export interface Categorization {
	table: string;
	listId: string;
	identifying: string[];
	context: string[];
}

/** How far a run of the AI model is. All numbers are rows. */
export interface AiProgress {
	done: number;
	total: number;
	/** Rows with a category that the model is certain about. */
	categorized: number;
	/** Rows with a category that the user should check. The rest of `done` fits into none. */
	unsure: number;
	/** Whether the user ended the run early. */
	stopped: boolean;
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
	/** The columns that the values of the rows are from. The user can choose others. */
	columns: string[];
	/** The kinds of rows with another category that the user did not choose, the row's own first. */
	groups: SimilarGroup[];
}

export interface SimilarGroup {
	pattern: string;
	/** How many rows there are. */
	rowCount: number;
	/** The first of them. */
	rows: SimilarRow[];
}

export interface SimilarRow {
	row: number;
	values: Row;
	/** The category that the row has now. */
	current: string | null;
}

export const categories = {
	list: () => call<Categories>('list_categories'),
	/** Creates the list if there is none with its id. */
	saveList: (list: CategoryList) => call<void>('save_category_list', { list }),
	/** Rows keep the categories that they have. */
	deleteList: (id: string) => call<void>('delete_category_list', { id }),
	useList: (categorization: Categorization) => call<void>('use_category_list', { categorization }),
	/**
	 * Lets the AI model come up with categories for a table, in addition to the existing ones.
	 * Nothing is stored. Returns false if `ai.stop` ended it.
	 */
	suggest: (table: string, existing: Category[], onCategory: (category: Category) => void) =>
		call<boolean>('suggest_categories', {
			table,
			existing,
			onCategory: new Channel(onCategory)
		}),
	countOpen: (table: string) => call<number>('count_open_rows', { table }),
	run: (table: string) => call<RunOutcome>('categorize_rows', { table }),
	/** Sorts what `run` leaves open. This can take long, and `ai.stop` ends it. */
	runAi: (table: string, onProgress: (progress: AiProgress) => void) =>
		call<AiProgress>('categorize_with_ai', { table, onProgress: new Channel(onProgress) }),
	/** Returns the number of rows that lost their category. */
	clearAutomatic: (table: string) => call<number>('clear_automatic_categories', { table }),
	/** `null` removes the category. */
	assign: (place: RowPlace, entryId: string | null) =>
		call<void>('assign_category', { place, entryId }),
	findSimilar: (place: RowPlace, entryId: string) =>
		call<SimilarRows>('find_similar_rows', { place, entryId }),
	/**
	 * Remembers which columns to show of similar rows. Returns their values for `rows`, in the same
	 * order.
	 */
	showSimilarColumns: (table: string, columns: string[], rows: number[]) =>
		call<Row[]>('show_similar_columns', { table, columns, rows }),
	/** Leaves out the rows in `except`. Returns the number of rows that changed. */
	assignSimilar: (table: string, entryId: string, patterns: string[], except: number[]) =>
		call<number>('assign_similar_rows', { table, entryId, patterns, except }),
	remember: (table: string, entryId: string, pattern: string) =>
		call<void>('remember_category', { table, entryId, pattern })
};
