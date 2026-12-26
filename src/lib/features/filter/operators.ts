import type { Column, ColumnType, Filter, FilterOperator, Table } from '#lib/api/index.ts';
import { describePeriod, isTime } from './periods.ts';

/** What filters have to know about a table. */
export type FilterTable = Pick<Table, 'name' | 'columns'>;

export const operatorLabels: Record<FilterOperator, string> = {
	contains: 'contains',
	equals: 'is',
	notEquals: 'is not',
	greaterThan: 'is more than',
	lessThan: 'is less than',
	atLeast: 'is at least',
	during: 'is in',
	isEmpty: 'is empty',
	isNotEmpty: 'is not empty'
};

const dateLabels: Partial<Record<FilterOperator, string>> = {
	greaterThan: 'is after',
	lessThan: 'is before',
	atLeast: 'is on or after'
};

/** The conditions to choose from. `atLeast` only comes from the ranges of charts. */
export function operatorsFor(type: ColumnType): FilterOperator[] {
	if (type === 'boolean') return ['equals', 'isEmpty', 'isNotEmpty'];
	if (type === 'text') return ['contains', 'equals', 'notEquals', 'isEmpty', 'isNotEmpty'];
	const inOrder: FilterOperator[] = [
		'equals',
		'notEquals',
		'greaterThan',
		'lessThan',
		'contains',
		'isEmpty',
		'isNotEmpty'
	];
	return isTime({ type }) ? ['during', ...inOrder] : inOrder;
}

export function operatorLabel(operator: FilterOperator, type: ColumnType): string {
	return (isTime({ type }) && dateLabels[operator]) || operatorLabels[operator];
}

export const needsValue = (operator: FilterOperator) =>
	operator !== 'isEmpty' && operator !== 'isNotEmpty';

const lists = new Intl.ListFormat('en', { type: 'disjunction' });

/** “EUR, GBP, or USD” */
export const orList = (values: string[]) => lists.format(values);

/** “price is more than 5” */
export function describeFilter({ column, operator, values }: Filter, columns: Column[]): string {
	const type = columns.find((other) => other.name === column)?.type ?? 'text';
	const label = `${column} ${operatorLabel(operator, type)}`;
	if (!needsValue(operator)) return label;
	return `${label} ${orList(operator === 'during' ? values.map(describePeriod) : values)}`;
}
