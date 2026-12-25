import { createContext } from 'svelte';
import { charts, messageOf, type ChartData, type ChartSpec, type Table } from '#lib/api/index.ts';

const MAX_ENTRIES = 300;

/**
 * Remembers chart data until something in the database changes. The catalog creates a new list of
 * tables after every change, so the list itself says which state of the database an entry is from.
 */
export class ChartCache {
	#entries = new Map<string, { data: ChartData; tables: Table[] }>();

	get(key: string) {
		return this.#entries.get(key);
	}

	set(key: string, data: ChartData, tables: Table[]) {
		this.#entries.delete(key);
		this.#entries.set(key, { data, tables });
		const [oldest] = this.#entries.keys();
		if (this.#entries.size > MAX_ENTRIES && oldest !== undefined) this.#entries.delete(oldest);
	}
}

export const [useChartCache, provideChartCache] = createContext<ChartCache>();

interface Request {
	spec: ChartSpec;
	key: string;
	tables: Table[];
}

/** The current data of one chart. */
export class ChartFeed {
	/** Belongs to `spec`. Old data stays until the new one is there. */
	data = $state.raw<ChartData | null>(null);
	spec = $state.raw<ChartSpec | null>(null);
	loading = $state(false);
	error = $state<string | null>(null);

	#cache: ChartCache;
	/** What to read next. Only the last request counts. */
	#wanted: Request | null = null;
	#reading: Promise<void> | null = null;

	constructor(cache: ChartCache) {
		this.#cache = cache;
	}

	/**
	 * Shows a chart as of the given list of tables. A feed reads one chart at a time, so requests in
	 * quick succession skip the ones in between instead of piling up in the database.
	 */
	async show(spec: ChartSpec, tables: Table[]) {
		const key = JSON.stringify(spec);
		const cached = this.#cache.get(key);
		if (cached) this.#receive(spec, cached.data);
		if (cached?.tables === tables) {
			this.#wanted = null;
			this.loading = false;
			return;
		}
		this.#wanted = { spec, key, tables };
		this.loading = true;
		this.#reading ??= this.#read();
		await this.#reading;
	}

	clear() {
		this.#wanted = null;
		this.data = null;
		this.spec = null;
		this.error = null;
		this.loading = false;
	}

	async #read() {
		while (this.#wanted) {
			const request: Request = this.#wanted;
			try {
				const data = await charts.data(request.spec);
				this.#cache.set(request.key, data, request.tables);
				if (request !== this.#wanted) continue;
				this.#receive(request.spec, data);
			} catch (error) {
				if (request !== this.#wanted) continue;
				this.error = messageOf(error);
				this.data = null;
			}
			this.#wanted = null;
			this.loading = false;
		}
		this.#reading = null;
	}

	#receive(spec: ChartSpec, data: ChartData) {
		this.error = null;
		// The same data belongs to the same chart, which does not have to be drawn again.
		if (this.data === data) return;
		this.spec = spec;
		this.data = data;
	}
}
