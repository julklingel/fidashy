import {
	catalog,
	enrich,
	messageOf,
	type AppendCheck,
	type AppendPlan,
	type Dataset,
	type EnrichOutcome,
	type JoinCheck,
	type SharedValues,
	type TableMatch
} from '#lib/api/index.ts';

export type Destination = 'new' | 'append' | 'enrich';

/** What makes a row a duplicate: all shared columns, or only chosen ones. */
export type CompareBy = 'all' | 'chosen';

/** A dataset that is ready to be saved, and where it should go. */
export class Output {
	destination = $state<Destination>('new');
	name = $state('');

	matches = $state.raw<TableMatch[]>([]);
	loading = $state(false);
	table = $state('');

	// Adding rows to an existing table
	onlyNew = $state(false);
	compareBy = $state<CompareBy>('all');
	compareColumns = $state<string[]>([]);
	appendCheck = $state.raw<AppendCheck | null>(null);
	checkingAppend = $state(false);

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
	/** What saving to an existing table changed. */
	outcome = $state.raw<EnrichOutcome | null>(null);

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
	/** Whether there is anything to recognize known rows by. */
	readonly canCompare = $derived(
		(this.match?.sharedColumns.length ?? 0) > 0 &&
			(this.compareBy === 'all' || this.compareColumns.length > 0)
	);
	readonly #appendPlan = $derived.by<AppendPlan>(() => ({
		datasetId: this.dataset.id,
		table: this.table,
		onlyNew: this.onlyNew,
		compare: this.compareBy === 'chosen' ? this.compareColumns : undefined
	}));
	/** The table that holds the data after saving. */
	readonly target = $derived(this.destination === 'new' ? this.name.trim() : this.table);
	readonly complete = $derived(
		this.destination === 'new'
			? this.name.trim() !== ''
			: this.table !== '' &&
					(this.destination === 'append'
						? !this.onlyNew || this.canCompare
						: this.tableKey !== '' &&
							this.datasetKey !== '' &&
							(this.newColumns.length > 0 || this.sharedValues !== 'keep' || this.addUnmatched))
	);

	#request = 0;
	#appendRequest = 0;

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

	setDestination(destination: Destination) {
		this.destination = destination;
		void this.#countNewRows();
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
		this.compareColumns = identifier ? [identifier.tableColumn] : [];
		void this.#countNewRows();
		this.setKeys(key?.left ?? '', key?.right ?? '');
	}

	setKeys(tableKey: string, datasetKey: string) {
		this.tableKey = tableKey;
		this.datasetKey = datasetKey;
		this.newColumns = [...this.addableColumns];
		void this.#countMatches();
	}

	setCompareBy(compareBy: CompareBy) {
		this.compareBy = compareBy;
		void this.#countNewRows();
	}

	setCompareColumns(columns: string[]) {
		this.compareColumns = columns;
		void this.#countNewRows();
	}

	async save() {
		this.saving = true;
		this.error = null;
		try {
			if (this.destination === 'new') {
				await catalog.create(this.dataset.id, this.name);
			} else if (this.destination === 'append') {
				this.outcome = await enrich.append(this.#appendPlan);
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

	async #countNewRows() {
		const request = ++this.#appendRequest;
		this.appendCheck = null;
		this.checkingAppend = this.destination === 'append' && this.table !== '' && this.canCompare;
		if (!this.checkingAppend) return;
		try {
			const check = await enrich.checkAppend(this.#appendPlan);
			if (request === this.#appendRequest) this.appendCheck = check;
		} catch (error) {
			if (request === this.#appendRequest) this.error = messageOf(error);
		} finally {
			if (request === this.#appendRequest) this.checkingAppend = false;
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
