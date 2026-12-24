import {
	merge,
	messageOf,
	type Dataset,
	type JoinRows,
	type KeyCandidate,
	type MergePlan,
	type MergeStrategy,
	type StackColumns,
	type StepCheck
} from '#lib/api/index.ts';

/** How one file is attached to the base of a join. */
export class JoinLink {
	included = $state(true);
	baseKey = $state('');
	key = $state('');

	constructor(
		readonly dataset: Dataset,
		readonly candidates: KeyCandidate[]
	) {
		this.baseKey = candidates[0]?.left ?? '';
		this.key = candidates[0]?.right ?? '';
	}

	readonly complete = $derived(this.baseKey !== '' && this.key !== '');
}

/** The user's choices for merging several files. */
export class Combination {
	readonly datasets: Dataset[];

	suggested = $state<MergeStrategy | null>(null);
	strategy = $state<MergeStrategy>('stack');
	loading = $state(true);
	running = $state(false);
	error = $state<string | null>(null);

	// Stacking rows
	sharedColumns = $state.raw<string[]>([]);
	columns = $state<StackColumns>('all');
	addSource = $state(true);
	dropDuplicates = $state(false);

	// Joining columns
	baseId = $state('');
	rows = $state<JoinRows>('base');
	links = $state.raw<JoinLink[]>([]);
	checks = $state.raw<Map<string, StepCheck>>(new Map());
	checking = $state(false);

	readonly base = $derived.by(() => this.datasets.find((dataset) => dataset.id === this.baseId));
	readonly #joins = $derived(
		this.links
			.filter((link) => link.included && link.complete)
			.map((link) => ({ datasetId: link.dataset.id, baseKey: link.baseKey, key: link.key }))
	);
	readonly complete = $derived(
		!this.loading &&
			(this.strategy === 'separate' ||
				(this.strategy === 'stack' && (this.columns === 'all' || this.sharedColumns.length > 0)) ||
				(this.strategy === 'join' &&
					this.#joins.length > 0 &&
					this.links.every((link) => !link.included || link.complete)))
	);

	#loaded = false;
	#request = 0;

	constructor(datasets: Dataset[]) {
		this.datasets = datasets;
	}

	async load() {
		if (this.#loaded) return;
		await this.#suggest();
		if (this.suggested) this.strategy = this.suggested;
	}

	async setBase(id: string) {
		this.baseId = id;
		await this.#suggest(id);
	}

	/** Counts matches for the chosen keys. Call it after changing one of them. */
	async check() {
		const request = ++this.#request;
		this.checks = new Map();
		this.checking = this.#joins.length > 0;
		if (!this.checking) return;
		try {
			const checks = await merge.check(this.baseId, this.#joins);
			if (request !== this.#request) return;
			this.checks = new Map(checks.map((check) => [check.datasetId, check]));
			this.error = null;
		} catch (error) {
			if (request === this.#request) this.error = messageOf(error);
		} finally {
			if (request === this.#request) this.checking = false;
		}
	}

	/** Returns the merged dataset, or null when the files stay separate. */
	async run(): Promise<Dataset | null> {
		if (this.strategy === 'separate') return null;
		this.running = true;
		this.error = null;
		try {
			const first = this.strategy === 'join' ? this.base : this.datasets[0];
			const suffix = this.strategy === 'join' ? 'joined' : 'combined';
			return await merge.run(this.#plan(), `${first?.name ?? 'files'}_${suffix}`);
		} catch (error) {
			this.error = messageOf(error);
			throw error;
		} finally {
			this.running = false;
		}
	}

	#plan(): MergePlan {
		if (this.strategy === 'join') {
			return { strategy: 'join', baseId: this.baseId, joins: this.#joins, rows: this.rows };
		}
		return {
			strategy: 'stack',
			datasetIds: this.datasets.map((dataset) => dataset.id),
			columns: this.columns,
			addSource: this.addSource,
			dropDuplicates: this.dropDuplicates
		};
	}

	async #suggest(baseId?: string) {
		const request = ++this.#request;
		this.loading = true;
		this.error = null;
		try {
			const suggestion = await merge.suggest(
				this.datasets.map((dataset) => dataset.id),
				baseId
			);
			if (request !== this.#request) return;
			this.suggested = suggestion.strategy;
			this.sharedColumns = suggestion.sharedColumns;
			this.baseId = suggestion.baseId;
			this.links = suggestion.links.flatMap(({ datasetId, keys }) => {
				const dataset = this.datasets.find((other) => other.id === datasetId);
				return dataset ? [new JoinLink(dataset, keys)] : [];
			});
			this.#loaded = true;
			this.loading = false;
			await this.check();
		} catch (error) {
			if (request === this.#request) this.error = messageOf(error);
		} finally {
			if (request === this.#request || this.#loaded) this.loading = false;
		}
	}
}
