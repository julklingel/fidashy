import { expect, it } from 'vitest';
import type { Filter } from '#lib/api/index.ts';
import { withFilter } from './filters.ts';

const filter = (operator: Filter['operator'], ...values: string[]): Filter => ({
	column: 'currency',
	operator,
	values
});

it('adds and replaces filters', () => {
	const [eur, not] = [filter('equals', 'EUR'), filter('notEquals', 'USD')];
	expect(withFilter([eur], not)).toEqual([eur, not]);
	expect(withFilter([eur, not], filter('equals', 'GBP'), eur)).toEqual([
		filter('equals', 'GBP'),
		not
	]);
});

it('joins the values of “is” on the same column', () => {
	const [eur, not] = [filter('equals', 'EUR'), filter('notEquals', 'USD')];
	expect(withFilter([eur, not], filter('equals', 'GBP', 'EUR'))).toEqual([
		filter('equals', 'EUR', 'GBP'),
		not
	]);
	expect(withFilter([eur, not], filter('equals', 'GBP'), not)).toEqual([
		filter('equals', 'EUR', 'GBP')
	]);
	const other = { ...eur, column: 'shop' };
	expect(withFilter([eur], other)).toEqual([eur, other]);
});
