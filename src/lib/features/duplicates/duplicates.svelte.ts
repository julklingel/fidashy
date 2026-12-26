import { messageOf, type DuplicateCheck } from '#lib/api/index.ts';

/** What makes a row a duplicate: all columns that can be compared, or only chosen ones. */
export type CompareBy = 'all' | 'chosen';

/** What makes a row a duplicate, whether to leave duplicates out, and what a check found. */
export class Duplicates<Result = DuplicateCheck> {
	skip = $state(false);
	compareBy = $state<CompareBy>('all');
	chosen = $state<string[]>([]);
	/** The columns that can be compared. */
	columns = $state.raw<string[]>([]);

	result = $state.raw<Result | null>(null);
	checking = $state(false);
	error = $state<string | null>(null);

	/** The columns to compare, or undefined for all of them. */
	readonly compare = $derived(this.compareBy === 'chosen' ? this.chosen : undefined);
	/** Whether there is anything to recognize a row by. */
	readonly possible = $derived(
		this.columns.length > 0 && (this.compareBy === 'all' || this.chosen.length > 0)
	);

	readonly #count: (compare?: string[]) => Promise<Result>;
	#request = 0;

	constructor(count: (compare?: string[]) => Promise<Result>) {
		this.#count = count;
	}

	/** Starts over with other data. `identifier` is the column that probably tells rows apart. */
	reset(columns: string[], identifier?: string) {
		this.columns = columns;
		this.chosen = identifier === undefined ? [] : [identifier];
		this.#forget();
	}

	setCompareBy(compareBy: CompareBy) {
		this.compareBy = compareBy;
		this.recheck();
	}

	setChosen(columns: string[]) {
		this.chosen = columns;
		this.recheck();
	}

	/** Checks again after something changed that matters for the result. */
	recheck() {
		this.#forget();
		void this.check();
	}

	/** Looks for duplicates, unless that is already known or under way. */
	async check() {
		if (this.result || this.checking || !this.possible) return;
		const request = ++this.#request;
		this.checking = true;
		try {
			const result = await this.#count(this.compare);
			if (request === this.#request) this.result = result;
		} catch (error) {
			if (request === this.#request) this.error = messageOf(error);
		} finally {
			if (request === this.#request) this.checking = false;
		}
	}

	#forget() {
		this.#request += 1;
		this.result = null;
		this.checking = false;
		this.error = null;
	}
}
