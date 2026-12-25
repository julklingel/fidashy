import { expect, it } from 'vitest';
import type { Column } from '#lib/api/index.ts';
import { describeFilter } from './operators.ts';

it('describes filters in the words of the column type', () => {
	const columns: Column[] = [{ name: 'day', type: 'date' }];
	const filter = { column: 'day', operator: 'lessThan' as const, value: '2024-12-31' };
	expect(describeFilter(filter, columns)).toBe('day is before 2024-12-31');
	expect(describeFilter(filter, [])).toBe('day is less than 2024-12-31');
	expect(describeFilter({ ...filter, operator: 'isEmpty' }, columns)).toBe('day is empty');
});
