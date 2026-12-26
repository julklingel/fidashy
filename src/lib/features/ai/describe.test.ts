import { expect, it } from 'vitest';
import { describeComputer, describeRun, formatMemory } from './describe.ts';

it('describes what a run did', () => {
	const run = { done: 10, total: 20, categorized: 7, unsure: 0, stopped: false };
	expect(describeRun({ ...run, done: 7 })).toBe('The AI categorized 7 rows');
	expect(describeRun({ ...run, unsure: 2 })).toBe(
		'The AI categorized 9 rows, 2 of them to check. Nothing fits 1 row'
	);
	expect(describeRun({ ...run, done: 7, stopped: true })).toBe(
		'Stopped. The AI categorized 7 rows'
	);
	expect(describeRun({ ...run, done: 0, stopped: true })).toBe('Stopped');
});

it('shows memory as it is sold', () => {
	expect(formatMemory(17_179_869_184)).toBe('16 GB');
	expect(formatMemory(16_700_000_000)).toBe('16 GB');
});

it('says what the recommendation is based on', () => {
	const status = { models: [], chosen: null, recommended: null, memory: 17_179_869_184 };
	expect(describeComputer({ ...status, isAccelerated: true })).toBe(
		'This computer has 16 GB of memory, and its graphics chip speeds up the AI.'
	);
	expect(describeComputer({ ...status, isAccelerated: false })).toContain('on its processor');
});
