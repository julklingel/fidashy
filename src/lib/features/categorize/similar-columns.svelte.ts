import { toast } from 'svelte-sonner';
import { categories as api, messageOf, type SimilarGroup } from '#lib/api/index.ts';

interface Shown {
	table: string;
	columns: string[];
	groups: SimilarGroup[];
}

/** The columns that are shown of similar rows. The choice is remembered for the table. */
export class SimilarColumns {
	/** What the user chose. The rows follow a moment later. */
	wanted = $state.raw<string[]>([]);
	#shown = $state.raw<Shown>({ table: '', columns: [], groups: [] });
	#reading = false;

	constructor(shown: Shown) {
		this.#shown = shown;
		this.wanted = shown.columns;
	}

	get columns(): string[] {
		return this.#shown.columns;
	}

	/** Always the same rows, with the values of `columns`. */
	get groups(): SimilarGroup[] {
		return this.#shown.groups;
	}

	async choose(columns: string[]) {
		this.wanted = columns;
		// One request at a time, so that the last choice is the one that is remembered.
		if (this.#reading) return;
		this.#reading = true;
		try {
			while (this.wanted !== this.columns) await this.#read(this.wanted);
		} catch (error) {
			this.wanted = this.columns;
			toast.error(messageOf(error));
		} finally {
			this.#reading = false;
		}
	}

	async #read(columns: string[]) {
		const { table, groups } = this.#shown;
		const rows = groups.flatMap((group) => group.rows.map(({ row }) => row));
		const values = await api.showSimilarColumns(table, columns, rows);
		let next = 0;
		this.#shown = {
			table,
			columns,
			groups: groups.map((group) => ({
				...group,
				rows: group.rows.map((row) => ({ ...row, values: values[next++] ?? [] }))
			}))
		};
	}
}
