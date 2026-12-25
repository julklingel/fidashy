import { toast } from 'svelte-sonner';
import {
	categories as api,
	messageOf,
	type CategoryList,
	type RowPlace,
	type SimilarGroup
} from '#lib/api/index.ts';
import type { TableView } from '#lib/features/browse/table-view.svelte.ts';
import { count } from '#lib/format.ts';
import type { Ai } from '#lib/features/ai/ai.svelte.ts';
import type { Categories } from './categories.svelte.ts';
import { labelOf } from './results.ts';
import type { Selection } from './selection.ts';

/** The row whose category is being chosen. */
interface Target {
	place: RowPlace;
	list: CategoryList;
	/** The cell that was clicked. */
	anchor: HTMLElement;
}

export interface Proposal {
	table: string;
	entryId: string;
	label: string;
	columns: string[];
	groups: SimilarGroup[];
}

/** Changes the categories in an open table and keeps everything that shows them up to date. */
export class CategoryEditing {
	target = $state.raw<Target | null>(null);
	/** Similar rows that the user can give the same category. */
	proposal = $state.raw<Proposal | null>(null);
	/** Rows without a category. Only known after `countOpen`. */
	open = $state<number | null>(null);
	busy = $state(false);
	/** True while similar rows are being looked for. */
	searching = $state(false);

	/** The last search for similar rows counts. It can take a moment in large tables. */
	#search = 0;

	constructor(
		readonly table: string,
		readonly view: TableView,
		readonly categories: Categories,
		/** Called after every change, so that charts and other windows follow. */
		readonly onchanged: () => void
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
			const { pattern, columns, groups } = await api.findSimilar(place, entryId);
			if (pattern === null || search !== this.#search) return;
			if (groups.length === 0) {
				await api.remember(place.table, entryId, pattern);
				return;
			}
			const label = labelOf(list, entryId);
			this.proposal = { table: place.table, entryId, label, columns, groups };
		} catch (error) {
			toast.error(messageOf(error));
		} finally {
			if (search === this.#search) this.searching = false;
		}
	}

	async acceptProposal({ patterns, except }: Selection) {
		if (!this.proposal) return;
		const { table, entryId, label } = this.proposal;
		await this.#work(async () => {
			const changed = await api.assignSimilar(table, entryId, patterns, except);
			this.proposal = null;
			await this.#show();
			toast.success(`${count(changed, 'more row')} now in “${label}”`);
		});
	}

	/** Uses what is known already, and then the AI model for the rest. */
	async run(ai: Ai) {
		await this.#work(async () => {
			const { categorized, open } = await api.run(this.table);
			// Sorting and filters may depend on the new categories.
			await this.view.open();
			await this.#show();
			if (categorized > 0)
				toast.success(`Categorized ${count(categorized, 'row')} from your earlier decisions`);
			if (open === 0) return;
			if (ai.busy) toast.info('The AI model is busy with something else.');
			else if (ai.status?.isInstalled) void ai.categorize(this.table);
			else {
				toast.info(`${count(open, 'row')} are of a kind that Fidashy does not know yet`, {
					description: 'Choose their category yourself, or let an AI on this computer do it.',
					action: { label: 'Set up AI', onClick: () => (ai.configuring = true) }
				});
			}
		});
	}

	/** Shows changes in place, also those by the AI model or another window. */
	async refresh() {
		await Promise.all([this.view.reload(), this.open !== null && this.countOpen()]);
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
		this.onchanged();
		await this.refresh();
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
