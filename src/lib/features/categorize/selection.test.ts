import { expect, it } from 'vitest';
import type { SimilarGroup } from '#lib/api/index.ts';
import { selectionOf } from './selection.ts';

const group = (pattern: string, rowCount: number, rows: number[]): SimilarGroup => ({
	pattern,
	rowCount,
	rows: rows.map((row) => ({ row, values: [], current: null }))
});
const groups = [group('house', 500, [1, 2, 3]), group('car', 2, [4, 5])];

it('takes rows that are not shown along with their group', () => {
	expect(selectionOf(groups, new Set())).toEqual({
		patterns: ['house', 'car'],
		except: [],
		rowCount: 502
	});
	expect(selectionOf(groups, new Set([2, 4, 5]))).toEqual({
		patterns: ['house'],
		except: [2],
		rowCount: 499
	});
	expect(selectionOf(groups, new Set([1, 2, 3, 4, 5]))).toEqual({
		patterns: [],
		except: [],
		rowCount: 0
	});
});
