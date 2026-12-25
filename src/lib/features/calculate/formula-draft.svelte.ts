import {
	calculate,
	messageOf,
	type FormulaCheck,
	type Table,
	type TableColumn
} from '#lib/api/index.ts';

/** Long enough to finish a word before the formula is tried. */
const SETTLE_MS = 250;

/** A calculated column while it is being written. The formula is tried after every change. */
export class FormulaDraft {
	name = $state('');
	/** Results for the first rows. Those of the last working formula stay while there is a mistake. */
	check = $state.raw<FormulaCheck | null>(null);
	error = $state<string | null>(null);
	/** True until the formula has been tried as it is now. */
	pending = $state(false);

	#formula = $state('');
	#timer: ReturnType<typeof setTimeout> | undefined;
	#request = 0;

	constructor(
		readonly table: Table,
		/** The column that is changed, or `null` for a new one. */
		readonly column: TableColumn | null
	) {
		this.name = column?.name ?? '';
		if (column?.formula) {
			this.#formula = column.formula;
			void this.#try();
		}
	}

	get formula(): string {
		return this.#formula;
	}

	set formula(formula: string) {
		if (formula === this.#formula) return;
		this.#formula = formula;
		this.#request += 1;
		clearTimeout(this.#timer);
		this.pending = formula.trim() !== '';
		if (this.pending) this.#timer = setTimeout(() => void this.#try(), SETTLE_MS);
		else {
			this.check = null;
			this.error = null;
		}
	}

	get isReady(): boolean {
		return (
			!this.pending && this.error === null && this.#formula.trim() !== '' && this.name.trim() !== ''
		);
	}

	/** Lets the AI model write the formula. Returns `null` if it was stopped. */
	suggest(wish: string): Promise<string | null> {
		return calculate.suggest(this.#described(), wish);
	}

	/** Returns the name of the column. */
	save(): Promise<string> {
		return calculate.save(this.#described());
	}

	close() {
		this.#request += 1;
		clearTimeout(this.#timer);
	}

	#described() {
		return {
			table: this.table.name,
			column: this.column?.name ?? null,
			name: this.name,
			formula: this.#formula
		};
	}

	async #try() {
		const request = ++this.#request;
		this.pending = true;
		try {
			const check = await calculate.check(this.#described());
			if (request !== this.#request) return;
			this.check = check;
			this.error = null;
		} catch (error) {
			if (request !== this.#request) return;
			this.error = messageOf(error);
		}
		this.pending = false;
	}
}
