import { clean, messageOf, type DuplicateRows, type KeptRow, type Table } from '#lib/api/index.ts';
import { Duplicates } from './duplicates.svelte.ts';

/** Finds the duplicates in a table, and removes them once the user has seen what that means. */
export class Removal {
	keep = $state<KeptRow>('first');
	busy = $state(false);
	error = $state<string | null>(null);

	readonly duplicates: Duplicates<DuplicateRows>;

	constructor(
		readonly table: Table,
		/** Columns that say nothing about whether two rows are the same. */
		ignored: ReadonlySet<string>
	) {
		this.duplicates = new Duplicates((compare) =>
			clean.findDuplicates({ table: table.name, compare, keep: this.keep })
		);
		this.duplicates.reset(
			table.columns.map((column) => column.name).filter((name) => !ignored.has(name))
		);
		void this.duplicates.check();
	}

	setKeep(keep: KeptRow) {
		this.keep = keep;
		this.duplicates.recheck();
	}

	/** Returns how many rows were removed, or `null` if that failed. */
	async run(): Promise<number | null> {
		this.busy = true;
		this.error = null;
		try {
			return await clean.removeDuplicates({
				table: this.table.name,
				compare: this.duplicates.compare,
				keep: this.keep
			});
		} catch (error) {
			this.error = messageOf(error);
			return null;
		} finally {
			this.busy = false;
		}
	}
}
