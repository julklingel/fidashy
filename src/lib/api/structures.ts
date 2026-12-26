import { call } from './client.ts';
import type { Position } from './types.ts';

/** Some of the tables, shown with the links between them. */
export interface Structure {
	id: string;
	name: string;
	tables: StructureTable[];
}

export interface StructureTable {
	table: string;
	/** Missing until the user has moved something in the structure. */
	position: Position | null;
}

export type TablePosition = Position & { table: string };

export const structures = {
	list: () => call<Structure[]>('list_structures'),
	create: (name: string) => call<Structure>('create_structure', { name }),
	rename: (id: string, name: string) => call<void>('rename_structure', { id, name }),
	delete: (id: string) => call<void>('delete_structure', { id }),
	addTables: (id: string, tables: string[]) => call<void>('add_to_structure', { id, tables }),
	/** Takes a table out of a structure, but does not delete it. */
	removeTable: (id: string, table: string) => call<void>('remove_from_structure', { id, table }),
	savePositions: (id: string, tables: TablePosition[]) =>
		call<void>('save_positions', { id, tables }),
	resetPositions: (id: string) => call<void>('reset_positions', { id })
};
