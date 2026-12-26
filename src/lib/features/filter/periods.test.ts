import { expect, it } from 'vitest';
import { describeFilter } from './operators.ts';
import { describePeriod, firstDay, partsOf, styleOf } from './periods.ts';

it('names periods', () => {
	const periods = ['lastMonth', '2025', '2025-Q1', '2025-03', '2025-01-15/2025-06-30'];
	expect(periods.map(describePeriod)).toEqual([
		'Last month',
		'2025',
		'Q1 2025',
		'Mar 2025',
		'Jan 15, 2025 – Jun 30, 2025'
	]);
	expect(describePeriod('2025-01-15/2025-01-15')).toBe('Jan 15, 2025');
	expect(periods.map(styleOf)).toEqual(['relative', 'calendar', 'calendar', 'calendar', 'days']);
	expect(['2025', '2025-Q3', '2025-11'].map(firstDay)).toEqual([
		'2025-01-01',
		'2025-07-01',
		'2025-11-01'
	]);
	const filter = { column: 'day', operator: 'during' as const, values: ['2025-Q1'] };
	expect(describeFilter(filter, [{ name: 'day', type: 'date' }])).toBe('day is in Q1 2025');
});

it('lists the parts of a year', () => {
	const parts = partsOf('2025');
	expect(parts).toHaveLength(16);
	expect(parts.slice(12).map(({ period }) => period)).toEqual([
		'2025-Q4',
		'2025-10',
		'2025-11',
		'2025-12'
	]);
	expect(parts[5]?.label).toBe('Apr');
});
