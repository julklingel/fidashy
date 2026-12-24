import { createContext } from 'svelte';
import { catalog, messageOf, type Table } from '#lib/api/index.ts';

/** The tables in the database, shared by the whole app. */
export class Catalog {
	tables = $state.raw<Table[]>([]);
	loaded = $state(false);
	error = $state<string | null>(null);

	get(name: string | null): Table | undefined {
		return this.tables.find((table) => table.name === name);
	}

	async refresh() {
		try {
			this.tables = await catalog.list();
			this.error = null;
		} catch (error) {
			this.error = messageOf(error);
		} finally {
			this.loaded = true;
		}
	}

	async rename(from: string, to: string) {
		await catalog.rename(from, to);
		await this.refresh();
	}

	async drop(name: string) {
		await catalog.drop(name);
		await this.refresh();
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
