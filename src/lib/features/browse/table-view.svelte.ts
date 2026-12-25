import { SvelteMap } from 'svelte/reactivity';
import {
	browse,
	messageOf,
	type Filter,
	type Row,
	type RowPlace,
	type Sort,
	type Table
} from '#lib/api/index.ts';
import { count, formatNumber } from '#lib/format.ts';
import type { Range } from './virtual.ts';

const PAGE_SIZE = 200;
const MAX_PAGES = 60;
/** Waiting briefly skips the pages that only fly past while dragging the scrollbar. */
const SETTLE_MS = 40;

/** “5 of 200 rows” */
export const describeRows = (view: TableView, table: Table) =>
	view.filters.length > 0
		? `${formatNumber(view.rowCount)} of ${count(table.rowCount, 'row')}`
		: count(table.rowCount, 'row');

/** How an open table starts. */
export interface ViewStart {
	sort: Sort | null;
	filters: Filter[];
	/** A column that should be on screen. */
	revealed: string | null;
}

/** One table with its current sorting and filters. Loads rows as they come into view. */
export class TableView {
	sort = $state.raw<Sort | null>(null);
	filters = $state.raw<Filter[]>([]);
	rowCount = $state(0);
	/** True while a new sorting or filter is prepared. The old rows stay visible meanwhile. */
	busy = $state(false);
	error = $state<string | null>(null);

	#viewId: string | null = null;
	#pages = new SvelteMap<number, Row[]>();
	#loading = new Set<string>();
	#visible: Range = { start: 0, end: 0 };
	#timer: ReturnType<typeof setTimeout> | undefined;
	#request = 0;

	constructor(
		readonly table: string,
		filters: Filter[] = [],
		sort: Sort | null = null
	) {
		this.sort = sort;
		this.filters = filters;
	}

	row(index: number): Row | undefined {
		return this.#pages.get(Math.floor(index / PAGE_SIZE))?.[index % PAGE_SIZE];
	}

	/** Applies a sorting and filters. The last call wins when several overlap. */
	async open(sort = this.sort, filters = this.filters): Promise<boolean> {
		const request = ++this.#request;
		this.busy = true;
		try {
			const view = await browse.open({ table: this.table, sort, filters });
			if (request !== this.#request) {
				void browse.close(view.id);
				return false;
			}
			this.#replaceView(view.id);
			this.rowCount = view.rowCount;
			this.sort = sort;
			this.filters = filters;
			this.error = null;
			this.#pages.clear();
			void this.#load(0);
			return true;
		} catch (error) {
			if (request === this.#request) this.error = messageOf(error);
			return false;
		} finally {
			if (request === this.#request) this.busy = false;
		}
	}

	/** Reads the rows on screen again, in the same order, after their values changed. */
	async reload() {
		// Replacing the pages one by one keeps the old rows visible until then.
		const viewId = this.#viewId;
		if (!viewId) return;
		const first = Math.floor(this.#visible.start / PAGE_SIZE);
		const last = Math.floor(Math.max(0, this.#visible.end - 1) / PAGE_SIZE);
		for (const page of this.#pages.keys()) {
			if (page < first || page > last) this.#pages.delete(page);
		}
		for (let page = first; page <= last; page += 1) {
			try {
				const rows = await browse.fetchRows(viewId, page * PAGE_SIZE, PAGE_SIZE);
				if (viewId !== this.#viewId) return;
				this.#pages.set(page, rows);
			} catch (error) {
				if (viewId === this.#viewId) this.error = messageOf(error);
				return;
			}
		}
	}

	/** Finds the stored row that is shown at a position. */
	locate(index: number): Promise<RowPlace> {
		return browse.locateRow(this.#viewId ?? '', index);
	}

	show(range: Range) {
		this.#visible = range;
		clearTimeout(this.#timer);
		this.#timer = setTimeout(() => this.#loadVisible(), SETTLE_MS);
	}

	close() {
		this.#request += 1;
		clearTimeout(this.#timer);
		this.#replaceView(null);
	}

	#replaceView(id: string | null) {
		if (this.#viewId) void browse.close(this.#viewId);
		this.#viewId = id;
	}

	#loadVisible() {
		if (this.#visible.end <= this.#visible.start) return;
		const first = Math.floor(this.#visible.start / PAGE_SIZE);
		const last = Math.floor((this.#visible.end - 1) / PAGE_SIZE);
		for (let page = first; page <= last; page += 1) void this.#load(page);
	}

	async #load(page: number) {
		const viewId = this.#viewId;
		const key = `${viewId}:${page}`;
		if (!viewId || this.#pages.has(page) || this.#loading.has(key)) return;
		if (page * PAGE_SIZE >= this.rowCount) return;
		this.#loading.add(key);
		try {
			const rows = await browse.fetchRows(viewId, page * PAGE_SIZE, PAGE_SIZE);
			if (viewId !== this.#viewId) return;
			this.#pages.set(page, rows);
			this.#evict();
		} catch (error) {
			if (viewId === this.#viewId) this.error = messageOf(error);
		} finally {
			this.#loading.delete(key);
		}
	}

	/** Drops the pages that are furthest from what is on screen. */
	#evict() {
		if (this.#pages.size <= MAX_PAGES) return;
		const current = Math.floor(this.#visible.start / PAGE_SIZE);
		const byDistance = [...this.#pages.keys()].sort(
			(a, b) => Math.abs(b - current) - Math.abs(a - current)
		);
		for (const page of byDistance.slice(0, this.#pages.size - MAX_PAGES)) this.#pages.delete(page);
	}
}
