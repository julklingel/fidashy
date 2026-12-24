import {
	catalog,
	enrich,
	messageOf,
	type Dataset,
	type JoinCheck,
	type SharedValues,
	type TableMatch
} from '#lib/api/index.ts';

export type Destination = 'new' | 'append' | 'enrich';

/** A dataset that is ready to be saved, and where it should go. */
export class Output {
	destination = $state<Destination>('new');
	name = $state('');

	matches = $state.raw<TableMatch[]>([]);
	loading = $state(false);
	table = $state('');

	// Matching rows of an existing table
	tableKey = $state('');
	datasetKey = $state('');
	newColumns = $state<string[]>([]);
	sharedValues = $state<SharedValues>('keep');
	addUnmatched = $state(false);
	check = $state.raw<JoinCheck | null>(null);

	saving = $state(false);
	saved = $state(false);
	error = $state<string | null>(null);

	readonly match = $derived(this.matches.find((match) => match.table === this.table));
	/** The best table, if one fits well enough to recommend it. */
	readonly suggested = $derived(this.matches.find((match) => match.suggestion !== 'none'));
	/** Columns of the file that the table lacks. The key is already there under its own name. */
	readonly addableColumns = $derived(
		(this.match?.newColumns ?? []).filter((column) => column !== this.datasetKey)
	);
	/** Existing columns whose type has to become more general to hold the new values. */
	readonly widened = $derived.by(() => {
		const writesValues = this.sharedValues !== 'keep' || this.addUnmatched;
		if (this.destination === 'enrich' && !writesValues) return [];
		return (this.match?.sharedColumns ?? []).filter(
			(column) => column.combinedType !== column.tableType
		);
	});
	/** The table that holds the data after saving. */
	readonly target = $derived(this.destination === 'new' ? this.name.trim() : this.table);
	readonly complete = $derived(
		this.destination === 'new'
			? this.name.trim() !== ''
			: this.table !== '' &&
					(this.destination === 'append' ||
						(this.tableKey !== '' &&
							this.datasetKey !== '' &&
							(this.newColumns.length > 0 || this.sharedValues !== 'keep' || this.addUnmatched)))
	);

	#request = 0;

	constructor(
		readonly dataset: Dataset,
		name: string
	) {
		this.name = name;
	}

	async load() {
		this.loading = true;
		try {
			this.matches = await enrich.matchTables(this.dataset.id);
			const best = this.matches[0];
			if (best) this.setTable(best.table);
		} catch (error) {
			this.error = messageOf(error);
		} finally {
			this.loading = false;
		}
	}

	setTable(table: string) {
		this.table = table;
		const key = this.match?.keys[0];
		this.setKeys(key?.left ?? '', key?.right ?? '');
	}

	setKeys(tableKey: string, datasetKey: string) {
		this.tableKey = tableKey;
		this.datasetKey = datasetKey;
		this.newColumns = [...this.addableColumns];
		void this.#countMatches();
	}

	async save() {
		this.saving = true;
		this.error = null;
		try {
			if (this.destination === 'new') {
				await catalog.create(this.dataset.id, this.name);
			} else if (this.destination === 'append') {
				await enrich.append(this.dataset.id, this.table);
			} else {
				await enrich.run({
					datasetId: this.dataset.id,
					table: this.table,
					tableKey: this.tableKey,
					datasetKey: this.datasetKey,
					newColumns: this.newColumns,
					sharedValues: this.sharedValues,
					addUnmatched: this.addUnmatched
				});
			}
			this.saved = true;
		} catch (error) {
			this.error = messageOf(error);
		} finally {
			this.saving = false;
		}
	}

	async #countMatches() {
		const request = ++this.#request;
		this.check = null;
		if (!this.table || !this.tableKey || !this.datasetKey) return;
		try {
			const check = await enrich.check(this.dataset.id, this.table, this.tableKey, this.datasetKey);
			if (request === this.#request) this.check = check;
		} catch (error) {
			if (request === this.#request) this.error = messageOf(error);
		}
	}
}
