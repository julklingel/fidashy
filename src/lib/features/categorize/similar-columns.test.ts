import { beforeEach, expect, it, vi } from 'vitest';
import { categories as api, type Row } from '#lib/api/index.ts';
import { SimilarColumns } from './similar-columns.svelte.ts';

const read = vi.spyOn(api, 'showSimilarColumns');
beforeEach(() => void read.mockReset());

const row = (row: number, value: string) => ({ row, values: [value], current: null });
const open = () =>
	new SimilarColumns({
		table: 't',
		columns: ['payee'],
		groups: [
			{ pattern: 'a', rowCount: 9, rows: [row(4, 'A1'), row(7, 'A2')] },
			{ pattern: 'b', rowCount: 1, rows: [row(5, 'B')] }
		]
	});

it('puts the values into the rows that are shown', async () => {
	read.mockResolvedValue([['1'], ['2'], ['3']]);
	const preview = open();
	await preview.choose(['value']);
	expect(read).toHaveBeenCalledExactlyOnceWith('t', ['value'], [4, 7, 5]);
	expect(preview.columns).toEqual(['value']);
	expect(preview.groups.map(({ rows }) => rows.map(({ values }) => values))).toEqual([
		[['1'], ['2']],
		[['3']]
	]);
});

it('reads the last choice after the one before, and skips those in between', async () => {
	const answers: ((rows: Row[]) => void)[] = [];
	read.mockImplementation(() => new Promise((resolve) => answers.push(resolve)));
	const preview = open();
	const done = preview.choose(['payee', 'value']);
	void preview.choose(['value']);
	void preview.choose(['value', 'day']);
	expect(preview.wanted).toEqual(['value', 'day']);
	expect(preview.columns).toEqual(['payee']);
	answers[0]?.([]);
	await vi.waitFor(() => expect(answers).toHaveLength(2));
	answers[1]?.([]);
	await done;
	expect(read.mock.calls.map(([, columns]) => columns)).toEqual([
		['payee', 'value'],
		['value', 'day']
	]);
	expect(preview.columns).toEqual(['value', 'day']);
});

it('goes back to the columns that are shown after a failure', async () => {
	read.mockRejectedValue('no');
	const preview = open();
	await preview.choose(['value']);
	expect(preview.wanted).toEqual(['payee']);
	expect(preview.columns).toEqual(['payee']);
});
