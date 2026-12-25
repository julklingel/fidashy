import { createContext } from 'svelte';
import {
	categories,
	messageOf,
	type Categories as Stored,
	type CategoryList,
	type CategorySetup,
	type Table
} from '#lib/api/index.ts';
import { resultColumns } from './results.ts';

/** The lists of categories and the tables that use them, shared by the whole window. */
export class Categories {
	#stored = $state.raw<Stored>({ lists: [], tables: [] });
	error = $state<string | null>(null);

	get lists(): CategoryList[] {
		return this.#stored.lists;
	}

	async refresh() {
		try {
			this.#stored = await categories.list();
			this.error = null;
		} catch (error) {
			this.error = messageOf(error);
		}
	}

	setup(table: string): CategorySetup | undefined {
		return this.#stored.tables.find((setup) => setup.table === table);
	}

	/** The list of a stored table. */
	listOf(table: string): CategoryList | undefined {
		const setup = this.setup(table);
		return setup && this.lists.find((list) => list.id === setup.listId);
	}

	/** Whether rows of a table have categories. For a linked table, one of its sources is enough. */
	covers(table: Table): boolean {
		return (table.linked?.sources ?? [table.name]).some((name) => this.setup(name) !== undefined);
	}

	resultColumns(table: Table): Set<string> {
		return resultColumns(table, this.#stored.tables);
	}

	/** The columns that say who chose a category. */
	originColumns(table: Table): Set<string> {
		return resultColumns(table, this.#stored.tables, ['origin']);
	}
}

export const [useCategories, provideCategories] = createContext<Categories>();
