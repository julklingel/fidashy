import { createContext } from 'svelte';
import { charts, messageOf, type ChartData, type ChartSpec, type Table } from '#lib/api/index.ts';

const MAX_ENTRIES = 100;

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

/** The current data of one chart. */
export class ChartFeed {
	/** Belongs to `spec`. Old data stays until the new one is there. */
	data = $state.raw<ChartData | null>(null);
	spec = $state.raw<ChartSpec | null>(null);
	loading = $state(false);
	error = $state<string | null>(null);

	#cache: ChartCache;
	#request = 0;

	constructor(cache: ChartCache) {
		this.#cache = cache;
	}

	/** Shows a chart as of the given list of tables. The last call wins when several overlap. */
	async show(spec: ChartSpec, tables: Table[]) {
		const request = ++this.#request;
		const key = JSON.stringify(spec);
		const cached = this.#cache.get(key);
		if (cached) this.#receive(spec, cached.data);
		if (cached?.tables === tables) {
			this.loading = false;
			return;
		}
		this.loading = true;
		try {
			const data = await charts.data(spec);
			this.#cache.set(key, data, tables);
			if (request === this.#request) this.#receive(spec, data);
		} catch (error) {
			if (request !== this.#request) return;
			this.error = messageOf(error);
			this.data = null;
		} finally {
			if (request === this.#request) this.loading = false;
		}
	}

	#receive(spec: ChartSpec, data: ChartData) {
		this.spec = spec;
		this.data = data;
		this.error = null;
	}
}
