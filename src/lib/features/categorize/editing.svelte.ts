import { toast } from 'svelte-sonner';
import {
	categories as api,
	messageOf,
	type CategoryList,
	type RowPlace,
	type SimilarGroup
} from '#lib/api/index.ts';
import type { TableView } from '#lib/features/browse/table-view.svelte.ts';
import type { Catalog } from '#lib/features/catalog/catalog.svelte.ts';
import { count } from '#lib/format.ts';
import type { Categories } from './categories.svelte.ts';
import { labelOf } from './results.ts';

/** The row whose category is being chosen. */
interface Target {
	place: RowPlace;
	list: CategoryList;
	/** The cell that was clicked. */
	anchor: HTMLElement;
}

interface Proposal {
	table: string;
	entryId: string;
	label: string;
	groups: SimilarGroup[];
}

/** Changes the categories in an open table and keeps everything that shows them up to date. */
export class CategoryEditing {
	target = $state.raw<Target | null>(null);
	/** Similar rows that the user can give the same category. */
	proposal = $state.raw<Proposal | null>(null);
	/** Patterns of the groups that are ticked. */
	ticked = $state<string[]>([]);
	open = $state<number | null>(null);
	busy = $state(false);
	/** True while similar rows are being looked for. */
	searching = $state(false);

	/** The last search for similar rows counts. It can take a moment in large tables. */
	#search = 0;

	constructor(
		readonly table: string,
		readonly view: TableView,
		readonly catalog: Catalog,
		readonly categories: Categories
	) {}

	async countOpen() {
		try {
			this.open = await api.countOpen(this.table);
		} catch (error) {
			toast.error(messageOf(error));
		}
	}

	async choose(index: number, anchor: HTMLElement) {
		try {
			const place = await this.view.locate(index);
			const list = this.categories.listOf(place.table);
			if (list) this.target = { place, list, anchor };
			else toast.info(`“${place.table}” has no categories yet. Add them in that table.`);
		} catch (error) {
			toast.error(messageOf(error));
		}
	}

	/** `null` removes the category. */
	async assign({ place, list }: Target, entryId: string | null) {
		const search = ++this.#search;
		try {
			await api.assign(place, entryId);
			await this.#show();
			if (entryId === null || search !== this.#search) return;
			this.searching = true;
			const { pattern, groups } = await api.findSimilar(place, entryId);
			if (pattern === null || search !== this.#search) return;
			if (groups.length === 0) {
				await api.remember(place.table, entryId, pattern);
				return;
			}
			// Rows that only look alike are up to the user.
			this.ticked = groups.map((group) => group.pattern).filter((other) => other === pattern);
			this.proposal = { table: place.table, entryId, label: labelOf(list, entryId), groups };
		} catch (error) {
			toast.error(messageOf(error));
		} finally {
			if (search === this.#search) this.searching = false;
		}
	}

	async acceptProposal() {
		if (!this.proposal) return;
		const { table, entryId, label } = this.proposal;
		await this.#work(async () => {
			const changed = await api.assignSimilar(table, entryId, this.ticked);
			this.proposal = null;
			await this.#show();
			toast.success(`${count(changed, 'more row')} now in “${label}”`);
		});
	}

	async run() {
		await this.#work(async () => {
			const { categorized } = await api.run(this.table);
			// Sorting and filters may depend on the new categories.
			await this.view.open();
			await this.#show();
			if (categorized > 0) toast.success(`Categorized ${count(categorized, 'row')}`);
			else toast.info('None of these rows are known yet. Choose the category of a row first.');
		});
	}

	async clearAutomatic() {
		await this.#work(async () => {
			const cleared = await api.clearAutomatic(this.table);
			await this.view.open();
			await this.#show();
			toast.success(`Removed the category of ${count(cleared, 'row')}`);
		});
	}

	async #show() {
		this.catalog.valuesChanged();
		await Promise.all([this.view.reload(), this.countOpen()]);
	}

	async #work(work: () => Promise<void>) {
		if (this.busy) return;
		this.busy = true;
		try {
			await work();
		} catch (error) {
			toast.error(messageOf(error));
		} finally {
			this.busy = false;
		}
	}
}
