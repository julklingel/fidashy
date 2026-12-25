import type { Category, CategoryList, CategorySetup, Column, Table } from '#lib/api/index.ts';

type Role = 'category' | 'subcategory' | 'origin';

/** Names of the columns with a result, also where a linked table shows them. */
export function resultColumns(
	table: Table,
	setups: CategorySetup[],
	roles: Role[] = ['category', 'subcategory']
): Set<string> {
	const isResult = (name: string, column: string) =>
		setups.some((setup) => setup.table === name && roles.some((role) => setup[role] === column));
	if (!table.linked) {
		return new Set(
			table.columns.map(({ name }) => name).filter((name) => isResult(table.name, name))
		);
	}
	return new Set(
		table.linked.columns
			.filter(({ links }) => links.some((link) => isResult(link.table, link.column)))
			.map(({ name }) => name)
	);
}

/** “Insurance › House insurance” */
export function labelOf(list: CategoryList, id: string): string {
	for (const category of list.categories) {
		if (category.id === id) return category.name;
		const sub = category.subcategories.find((sub) => sub.id === id);
		if (sub) return `${category.name} › ${sub.name}`;
	}
	return '';
}

/** The columns that can say what a row is about. */
export function describingColumns(table: Table, setup: CategorySetup | undefined): Column[] {
	const results = setup ? [setup.category, setup.subcategory, setup.origin] : [];
	return table.columns.filter(
		({ name, type }) => (type === 'text' || type === 'integer') && !results.includes(name)
	);
}

const TELLING =
	/payee|payer|vendor|merchant|supplier|purpose|description|reference|details|text|empf|zweck|beschreibung|auftraggeber|begünstigte|lieferant|händler/i;

/** What to start with, so that most users only have to confirm it. */
export function suggestDescribing(columns: Column[]): string[] {
	const text = columns.filter(({ type }) => type === 'text');
	const telling = text.filter(({ name }) => TELLING.test(name));
	return (telling.length > 0 ? telling : text.slice(0, 1)).map(({ name }) => name);
}

/** The columns that can tell the AI model more about a row. */
export function contextColumns(
	table: Table,
	setup: CategorySetup | undefined,
	identifying: string[]
): Column[] {
	const others = setup ? [setup.category, setup.subcategory, setup.origin] : [];
	return table.columns.filter(({ name }) => ![...others, ...identifying].includes(name));
}

/** Amounts and dates tell apart what has the same text. */
export const suggestContext = (columns: Column[]) =>
	columns
		.filter(({ type }) => type === 'decimal' || type === 'date' || type === 'timestamp')
		.map(({ name }) => name);

/** Leaves out entries without a name, which are only there to be filled in. */
export function withoutBlanks(categories: Category[]): Category[] {
	return categories
		.map((category) => ({ ...category, subcategories: withoutBlanks(category.subcategories) }))
		.filter(
			({ name, description, subcategories }) =>
				name.trim() !== '' || description.trim() !== '' || subcategories.length > 0
		);
}

/** The categories and subcategories of `before` that are no longer in `after`. */
export function removed(before: Category[], after: Category[]): string[] {
	const all = (categories: Category[]) =>
		categories.flatMap((category) => [category, ...category.subcategories]);
	const kept = new Set(all(after).map(({ id }) => id));
	return all(before)
		.filter(({ id }) => !kept.has(id))
		.map(({ name }) => name);
}
