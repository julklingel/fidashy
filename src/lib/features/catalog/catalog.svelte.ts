import { createContext } from 'svelte';
import { SvelteMap } from 'svelte/reactivity';
import { catalog, messageOf, type ColumnPlace, type Position, type Table } from '#lib/api/index.ts';

/** The tables in the database, shared by the whole app. */
export class Catalog {
	tables = $state.raw<Table[]>([]);
	loaded = $state(false);
	/** Counts how often the tables were read, which happens after every change of their content. */
	version = $state(0);
	/** The label of the window that made the last change, or `null` for this one. */
	changedBy = $state<string | null>(null);
	error = $state<string | null>(null);

	/** Layouts that changed since the tables were read. The tables stay the same objects, so an open
	 * one keeps its place. */
	#layouts = new SvelteMap<string, ColumnPlace[]>();

	get(name: string | null): Table | undefined {
		return this.tables.find((table) => table.name === name);
	}

	async refresh() {
		try {
			this.tables = await catalog.list();
			this.#layouts.clear();
			this.error = null;
		} catch (error) {
			this.error = messageOf(error);
		} finally {
			this.loaded = true;
			this.changedBy = null;
			this.version += 1;
		}
	}

	/**
	 * Call it after values changed, but neither the tables nor their rows. Charts and other windows
	 * then read them again, while an open table can stay where it is.
	 */
	valuesChanged(by: string | null = null) {
		this.tables = [...this.tables];
		this.changedBy = by;
		this.version += 1;
	}

	async rename(from: string, to: string) {
		await catalog.rename(from, to);
		await this.refresh();
	}

	async drop(name: string) {
		await catalog.drop(name);
		await this.refresh();
	}

	/** Remembers where tables are in the structure view, which shows them there right away. */
	async savePositions(positions: ReadonlyMap<string, Position>) {
		this.tables = this.tables.map((table) => ({
			...table,
			position: positions.get(table.name) ?? table.position
		}));
		await catalog.savePositions(
			Array.from(positions, ([table, position]) => ({ table, ...position }))
		);
	}

	async resetPositions() {
		await catalog.resetPositions();
		await this.refresh();
	}

	/** How the table view arranges the columns of a table. */
	layoutOf(table: Table): ColumnPlace[] {
		return this.#layouts.get(table.name) ?? table.layout;
	}

	/** Shows the columns like this right away and remembers it. */
	async saveLayout(table: Table, columns: ColumnPlace[]) {
		const before = this.layoutOf(table);
		this.#layouts.set(table.name, columns);
		try {
			await catalog.saveLayout(table.name, columns);
		} catch (error) {
			this.#layouts.set(table.name, before);
			throw error;
		}
	}

	/** Names of the linked tables that read from a table, or only from one of its columns. */
	linkedTo(table: string, column?: string): string[] {
		return this.tables
			.filter(({ linked }) =>
				linked?.columns.some(({ links }) =>
					links.some((l) => l.table === table && (column === undefined || l.column === column))
				)
			)
			.map(({ name }) => name);
	}

	/** A name based on `wanted` that no table has yet. */
	freeName(wanted: string): string {
		const taken = new Set(this.tables.map((table) => table.name.toLowerCase()));
		let name = wanted;
		for (let suffix = 2; taken.has(name.toLowerCase()); suffix += 1) name = `${wanted}_${suffix}`;
		return name;
	}
}

export const [useCatalog, provideCatalog] = createContext<Catalog>();
