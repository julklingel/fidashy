import type { ColumnType, LinkedTable, Table } from '#lib/api/index.ts';
import { normalize } from '#lib/features/catalog/links.ts';

/** A column of a linked table while it is being edited. */
export interface Mapping {
	/** Keeps the row in place while its name changes. */
	id: string;
	name: string;
	/** Follows the source columns if missing. */
	type: ColumnType | null;
	/** The chosen column for each source table that fills this one. */
	sources: Record<string, string>;
}

const create = (name: string, sources: Record<string, string> = {}): Mapping => ({
	id: crypto.randomUUID(),
	name,
	type: null,
	sources
});

export const emptyMapping = () => create('');

const isFilled = (mapping: Mapping) => Object.keys(mapping.sources).length > 0;

/** Adds the unused columns of a table: to mappings with the same name, or as new ones. */
export function addSource(mappings: Mapping[], table: Table): Mapping[] {
	const result = mappings.map((mapping) => ({ ...mapping, sources: { ...mapping.sources } }));
	for (const name of unused(mappings, table)) {
		const same = (other: string) => normalize(other) === normalize(name);
		const match = result.find(
			({ name: own, sources }) =>
				!(table.name in sources) && (same(own) || Object.values(sources).some(same))
		);
		if (match) match.sources[table.name] = name;
		else result.push(create(freeName(result, name), { [table.name]: name }));
	}
	return result;
}

/** Removes a table and the mappings that only it filled. */
export function removeSource(mappings: Mapping[], table: string): Mapping[] {
	return mappings
		.map((mapping) => {
			const { [table]: _, ...sources } = mapping.sources;
			return { ...mapping, sources };
		})
		.filter(isFilled);
}

/**
 * Fills a mapping with another column, or with none if `column` is empty. A column that was used
 * in another mapping moves, and that one disappears if nothing else fills it. A mapping without a
 * name takes the one of the column.
 */
export function assign(mappings: Mapping[], id: string, table: string, column: string): Mapping[] {
	return mappings.flatMap((mapping) => {
		const { [table]: current, ...others } = mapping.sources;
		if (mapping.id === id) {
			if (!column) return { ...mapping, sources: others };
			const name = mapping.name.trim() ? mapping.name : freeName(mappings, column);
			return { ...mapping, name, sources: { ...others, [table]: column } };
		}
		if (!column || current !== column) return mapping;
		const rest = { ...mapping, sources: others };
		return isFilled(rest) ? rest : [];
	});
}

/** Lets one mapping take over the source columns of another one, which then disappears. */
export function combine(mappings: Mapping[], from: string, into: string): Mapping[] {
	const taken = mappings.find(({ id }) => id === from);
	const target = mappings.find(({ id }) => id === into);
	if (!taken || !target || taken === target) return mappings;
	// The user may have filled one of them in the meantime.
	if (Object.keys(taken.sources).some((table) => table in target.sources)) return mappings;
	return mappings
		.filter((mapping) => mapping !== taken)
		.map((mapping) =>
			mapping === target ? { ...target, sources: { ...target.sources, ...taken.sources } } : mapping
		);
}

/** Drops rows that were added but never filled in. */
export const withoutBlank = (mappings: Mapping[]) =>
	mappings.filter((mapping) => mapping.name.trim() !== '' || isFilled(mapping));

/** Columns of a table that no mapping uses. */
export function unused(mappings: Mapping[], table: Table): string[] {
	const used = new Set(mappings.map((mapping) => mapping.sources[table.name]));
	return table.columns.map((column) => column.name).filter((name) => !used.has(name));
}

export function toDefinition(sources: string[], mappings: Mapping[]): LinkedTable {
	return {
		sources,
		columns: mappings.map((mapping) => ({
			name: mapping.name.trim(),
			type: mapping.type,
			links: sources.flatMap((table) => {
				const column = mapping.sources[table];
				return column === undefined ? [] : { table, column };
			})
		}))
	};
}

export function fromDefinition({ columns }: LinkedTable): Mapping[] {
	return columns.map(({ name, type, links }) => ({
		...create(name, Object.fromEntries(links.map((link) => [link.table, link.column]))),
		type
	}));
}

/** The first reason why the mappings cannot be saved. */
export function problemOf(sources: string[], mappings: Mapping[]): string | null {
	if (sources.length === 0) return 'Choose the source tables.';
	if (mappings.length === 0) return 'Add at least one column.';
	const names = new Set<string>();
	for (const mapping of mappings) {
		const name = mapping.name.trim();
		if (!name) return 'Every column needs a name.';
		if (names.has(name.toLowerCase())) return `There are two columns named “${name}”.`;
		names.add(name.toLowerCase());
		if (!isFilled(mapping)) return `Choose a source column for “${name}”.`;
	}
	const idle = sources.find((table) => !mappings.some((mapping) => table in mapping.sources));
	return idle === undefined ? null : `No column of “${idle}” is used.`;
}

function freeName(mappings: Mapping[], wanted: string): string {
	const taken = new Set(mappings.map((mapping) => mapping.name.toLowerCase()));
	let name = wanted;
	for (let suffix = 2; taken.has(name.toLowerCase()); suffix += 1) name = `${wanted}_${suffix}`;
	return name;
}
