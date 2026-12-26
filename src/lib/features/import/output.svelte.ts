import {
	analysis,
	catalog,
	enrich,
	messageOf,
	type Dataset,
	type JoinCheck,
	type MatchProgress,
	type SavedRows,
	type SharedValues,
	type TableMatch
} from '#lib/api/index.ts';
import { Duplicates } from '#lib/features/duplicates/duplicates.svelte.ts';

export type Destination = 'new' | 'append' | 'enrich';

/** A dataset that is ready to be saved, and where it should go. */
export class Output {
	destination = $state<Destination>('new');
	name = $state('');

	matches = $state.raw<TableMatch[]>([]);
	loading = $state(false);
	/** The table that is being compared right now. */
	progress = $state.raw<MatchProgress | null>(null);
	table = $state('');

	/** Rows that appear more than once in the file, for a new table. */
	readonly repeated: Duplicates;
	/** Rows that the existing table already has. */
	readonly known: Duplicates;

	// Matching rows of an existing table
	tableKey = $state('');
	datasetKey = $state('');
	newColumns = $state<string[]>([]);
	sharedValues = $state<SharedValues>('keep');
	addUnmatched = $state(false);
	check = $state.raw<JoinCheck | null>(null);
	checking = $state(false);

	saving = $state(false);
	saved = $state(false);
	error = $state<string | null>(null);
	/** What saving did. */
	outcome = $state.raw<SavedRows | null>(null);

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
	readonly complete = $derived.by(() =>
		this.destination === 'new'
			? this.name.trim() !== '' && (!this.repeated.skip || this.repeated.possible)
			: this.table !== '' &&
				(this.destination === 'append'
					? !this.known.skip || this.known.possible
					: this.tableKey !== '' &&
						this.datasetKey !== '' &&
						(this.newColumns.length > 0 || this.sharedValues !== 'keep' || this.addUnmatched))
	);

	#request = 0;

	constructor(
		readonly dataset: Dataset,
		name: string
	) {
		this.name = name;
		this.repeated = new Duplicates((compare) => analysis.checkDuplicates(dataset.id, compare));
		this.repeated.reset(
			dataset.columns.map((column) => column.name),
			dataset.columns.find((column) => column.likelyKey)?.name
		);
		this.known = new Duplicates((compare) =>
			enrich.checkAppend({ datasetId: dataset.id, table: this.table, onlyNew: true, compare })
		);
		void this.repeated.check();
	}

	/** Compares the dataset with the tables that exist. */
	async load() {
		this.loading = true;
		try {
			this.matches = await enrich.matchTables(
				this.dataset.id,
				(progress) => (this.progress = progress)
			);
			const best = this.matches[0];
			if (best) this.setTable(best.table);
		} catch (error) {
			this.error = messageOf(error);
		} finally {
			this.loading = false;
		}
	}

	setDestination(destination: Destination) {
		this.destination = destination;
		this.#countDuplicates();
	}

	setTable(table: string) {
		this.table = table;
		const key = this.match?.keys[0];
		const shared = this.match?.sharedColumns ?? [];
		const identifier =
			shared.find((c) => c.tableColumn === key?.left && c.datasetColumn === key.right) ??
			shared.find((c) =>
				this.dataset.columns.some((d) => d.name === c.datasetColumn && d.likelyKey)
			);
		this.known.reset(
			shared.map((column) => column.tableColumn),
			identifier?.tableColumn
		);
		this.#countDuplicates();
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
				this.outcome = await catalog.create({
					datasetId: this.dataset.id,
					name: this.name,
					onlyNew: this.repeated.skip,
					compare: this.repeated.compare
				});
			} else if (this.destination === 'append') {
				this.outcome = await enrich.append({
					datasetId: this.dataset.id,
					table: this.table,
					onlyNew: this.known.skip,
					compare: this.known.compare
				});
			} else {
				this.outcome = await enrich.run({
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

	/** Only the check for the chosen destination runs, because it reads all rows. */
	#countDuplicates() {
		if (this.destination === 'new') void this.repeated.check();
		if (this.destination === 'append') void this.known.check();
	}

	async #countMatches() {
		const request = ++this.#request;
		this.check = null;
		this.checking = this.table !== '' && this.tableKey !== '' && this.datasetKey !== '';
		if (!this.checking) return;
		try {
			const check = await enrich.check(this.dataset.id, this.table, this.tableKey, this.datasetKey);
			if (request === this.#request) this.check = check;
		} catch (error) {
			if (request === this.#request) this.error = messageOf(error);
		} finally {
			if (request === this.#request) this.checking = false;
		}
	}
}
