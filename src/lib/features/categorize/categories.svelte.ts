import { createContext } from 'svelte';
import {
	categories,
	messageOf,
	type Categories as Stored,
	type CategoryList,
	type CategorySetup,
	type Table
} from '#lib/api/index.ts';
import { CategoryDraft } from './draft.svelte.ts';
import { resultColumns } from './results.ts';

/** The lists of categories and the tables that use them, shared by the whole window. */
export class Categories {
	#stored = $state.raw<Stored>({ lists: [], tables: [] });
	loaded = $state(false);
	error = $state<string | null>(null);
	/** Kept here, so that nothing is lost when the user opens something else in between. */
	#drafts = new Map<string, CategoryDraft>();

	get lists(): CategoryList[] {
		return this.#stored.lists;
	}

	get(id: string | null): CategoryList | undefined {
		return this.lists.find((list) => list.id === id);
	}

	/** What the user is changing in a list. */
	draft(list: CategoryList): CategoryDraft {
		let draft = this.#drafts.get(list.id);
		if (!draft) {
			draft = new CategoryDraft(list.categories);
			this.#drafts.set(list.id, draft);
		}
		return draft;
	}

	async refresh() {
		try {
			this.#stored = await categories.list();
			this.error = null;
		} catch (error) {
			this.error = messageOf(error);
		} finally {
			this.loaded = true;
		}
	}

	async save(list: CategoryList) {
		await categories.saveList(list);
		await this.refresh();
	}

	async delete(id: string) {
		await categories.deleteList(id);
		this.#drafts.delete(id);
		await this.refresh();
	}

	/** The tables that use a list. */
	setups(id: string): CategorySetup[] {
		return this.#stored.tables.filter(({ listId }) => listId === id);
	}

	setup(table: string): CategorySetup | undefined {
		return this.#stored.tables.find((setup) => setup.table === table);
	}

	/** The list of a stored table. */
	listOf(table: string): CategoryList | undefined {
		const setup = this.setup(table);
		return setup && this.get(setup.listId);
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
