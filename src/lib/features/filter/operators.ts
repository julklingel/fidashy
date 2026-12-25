import type { Column, ColumnType, Filter, FilterOperator } from '#lib/api/index.ts';

export const operatorLabels: Record<FilterOperator, string> = {
	contains: 'contains',
	equals: 'is',
	notEquals: 'is not',
	greaterThan: 'is more than',
	lessThan: 'is less than',
	atLeast: 'is at least',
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
	return ['equals', 'notEquals', 'greaterThan', 'lessThan', 'contains', 'isEmpty', 'isNotEmpty'];
}

export function operatorLabel(operator: FilterOperator, type: ColumnType): string {
	const isDate = type === 'date' || type === 'timestamp';
	return (isDate && dateLabels[operator]) || operatorLabels[operator];
}

export const needsValue = (operator: FilterOperator) =>
	operator !== 'isEmpty' && operator !== 'isNotEmpty';

/** “price is more than 5” */
export function describeFilter({ column, operator, value }: Filter, columns: Column[]): string {
	const type = columns.find((other) => other.name === column)?.type ?? 'text';
	const label = `${column} ${operatorLabel(operator, type)}`;
	return needsValue(operator) ? `${label} ${value}` : label;
}
