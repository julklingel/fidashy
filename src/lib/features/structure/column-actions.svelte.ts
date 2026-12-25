import { toast } from 'svelte-sonner';
import {
	messageOf,
	structure,
	type ColumnType,
	type Format,
	type Table,
	type TypeCheck,
	type TypeOutcome
} from '#lib/api/index.ts';
import type { Catalog } from '#lib/features/catalog/catalog.svelte.ts';
import { columnTypes } from '#lib/features/catalog/column-type.ts';

interface PendingChange {
	table: Table;
	column: string;
	type: ColumnType;
	check: TypeCheck;
}

/** Deletes columns and changes their type, and asks first if that affects values. */
export class ColumnActions {
	/** The column whose deletion waits for confirmation. */
	deleting = $state.raw<{ table: Table; column: string } | null>(null);
	/** The change of type that waits for confirmation. */
	changing = $state.raw<PendingChange | null>(null);
	format = $state<Format>('standard');
	busy = $state(false);

	constructor(readonly catalog: Catalog) {}

	async drop() {
		if (!this.deleting) return;
		const { table, column } = this.deleting;
		const done = await this.#run(() => structure.dropColumn(table.name, column));
		this.deleting = null;
		if (done) toast.success(`Deleted “${column}” from “${table.name}”`);
	}

	/** `null` lets a linked column follow its sources. */
	async changeType(table: Table, column: string, type: ColumnType | null) {
		if (this.busy) return;
		if (type === null) {
			await this.#apply(table, column, null, 'standard');
			return;
		}
		// Large tables take a moment.
		const waiting = toast.loading(`Checking the values of “${column}”`);
		this.busy = true;
		try {
			const check = await structure.checkType({ table: table.name, column, type });
			const best = check.outcomes[0]!;
			this.format = best.format;
			const isExact = best.lost === 0 && best.changed === 0 && best.shortYears === 0;
			if (!isExact || readable(check).length > 1) {
				this.changing = { table, column, type, check };
				return;
			}
		} catch (error) {
			toast.error(messageOf(error));
			return;
		} finally {
			toast.dismiss(waiting);
			this.busy = false;
		}
		await this.#apply(table, column, type, this.format);
	}

	async confirmChange() {
		if (!this.changing) return;
		const { table, column, type } = this.changing;
		await this.#apply(table, column, type, this.format);
		this.changing = null;
	}

	async #apply(table: Table, column: string, type: ColumnType | null, format: Format) {
		const change = { table: table.name, column, type, format };
		if (await this.#run(() => structure.changeType(change))) {
			toast.success(
				type
					? `“${column}” is now: ${columnTypes[type].label}`
					: `“${column}” now follows its source columns`
			);
		}
	}

	async #run(work: () => Promise<void>): Promise<boolean> {
		this.busy = true;
		try {
			await work();
			await this.catalog.refresh();
			return true;
		} catch (error) {
			toast.error(messageOf(error));
			return false;
		} finally {
			this.busy = false;
		}
	}
}

/** The ways to read the values that work for at least some of them. */
export const readable = ({ values, outcomes }: TypeCheck): TypeOutcome[] =>
	outcomes.filter((outcome) => outcome.lost < values);
