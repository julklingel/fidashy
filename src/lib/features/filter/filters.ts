import { filters as api, messageOf, type Filter } from '#lib/api/index.ts';

/**
 * Adds a filter, or puts it in the place of another one. Rows have to fit all filters, so a second
 * “is” on the same column adds its values to the first one instead.
 */
export function withFilter(filters: Filter[], added: Filter, replaced?: Filter): Filter[] {
	const same = filters.find(
		(other) =>
			other !== replaced &&
			added.operator === 'equals' &&
			other.operator === 'equals' &&
			other.column === added.column
	);
	if (same) {
		const joined = { ...same, values: [...new Set([...same.values, ...added.values])] };
		return filters
			.filter((other) => other !== replaced)
			.map((other) => (other === same ? joined : other));
	}
	return replaced
		? filters.map((other) => (other === replaced ? added : other))
		: [...filters, added];
}

/**
 * Checks the filters that are new, and returns an error to show, or null. The others are left
 * alone, so that one whose column is gone never keeps the user from removing it.
 */
export async function checkNew(
	table: string,
	before: Filter[],
	after: Filter[]
): Promise<string | null> {
	const added = after.filter((filter) => !before.includes(filter));
	if (added.length === 0) return null;
	try {
		await api.check(table, added);
		return null;
	} catch (error) {
		return messageOf(error);
	}
}
