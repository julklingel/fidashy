import type { Column, ColumnType, FormulaFunction, FunctionGroup } from '#lib/api/index.ts';

export const groups: { id: FunctionGroup; label: string }[] = [
	{ id: 'conditions', label: 'Conditions' },
	{ id: 'numbers', label: 'Numbers' },
	{ id: 'text', label: 'Text' },
	{ id: 'dates', label: 'Dates' }
];

/** The columns in the examples of the Rust side, and the types that can take their place. */
const placeholders: Record<string, ColumnType[]> = {
	'[Text]': ['text'],
	'[Number]': ['decimal', 'integer'],
	'[Date]': ['date', 'timestamp']
};

/** `[name]`, as formulas write a column. */
export const reference = (name: string) => `[${name.replaceAll(']', ']]')}]`;

/** An example with columns of the table, as far as it has some that fit. */
export function exampleFor(example: string, columns: Column[]): string {
	return example.replace(/\[(Text|Number|Date)\]/g, (placeholder) => {
		for (const type of placeholders[placeholder] ?? []) {
			const column = columns.find((column) => column.type === type);
			if (column) return reference(column.name);
		}
		return placeholder;
	});
}

/** Functions whose name or description contains a text. */
export function findFunctions(functions: FormulaFunction[], search: string): FormulaFunction[] {
	const wanted = search.trim().toLowerCase();
	return functions.filter(({ name, description }) =>
		`${name} ${description}`.toLowerCase().includes(wanted)
	);
}
