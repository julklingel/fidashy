import { createContext } from 'svelte';
import { messageOf, structures, type Position, type Structure } from '#lib/api/index.ts';

/** The structures with the names of their tables, shared by the whole app. */
export class Structures {
	all = $state.raw<Structure[]>([]);
	loaded = $state(false);
	error = $state<string | null>(null);

	get(id: string | null): Structure | undefined {
		return this.all.find((structure) => structure.id === id);
	}

	/** Also call it after tables were renamed or deleted. */
	async refresh() {
		try {
			this.all = await structures.list();
			this.error = null;
		} catch (error) {
			this.error = messageOf(error);
		} finally {
			this.loaded = true;
		}
	}

	async create(name: string): Promise<Structure> {
		const structure = await structures.create(name);
		await this.refresh();
		return structure;
	}

	async rename(id: string, name: string) {
		await structures.rename(id, name);
		await this.refresh();
	}

	async delete(id: string) {
		await structures.delete(id);
		await this.refresh();
	}

	async addTables(id: string, tables: string[]) {
		await structures.addTables(id, tables);
		await this.refresh();
	}

	async removeTable(id: string, table: string) {
		await structures.removeTable(id, table);
		await this.refresh();
	}

	/** Remembers where tables are, which shows them there right away. */
	async savePositions(id: string, positions: ReadonlyMap<string, Position>) {
		this.all = this.all.map((structure) =>
			structure.id === id
				? {
						...structure,
						tables: structure.tables.map(({ table, position }) => ({
							table,
							position: positions.get(table) ?? position
						}))
					}
				: structure
		);
		await structures.savePositions(
			id,
			Array.from(positions, ([table, position]) => ({ table, ...position }))
		);
	}

	async resetPositions(id: string) {
		await structures.resetPositions(id);
		await this.refresh();
	}
}

export const [useStructures, provideStructures] = createContext<Structures>();
