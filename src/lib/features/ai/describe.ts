import type { AiProgress, AiStatus, ModelStatus } from '#lib/api/index.ts';
import { count, formatNumber } from '#lib/format.ts';

/** What came out of a run, in one or two sentences. */
export function describeRun({ done, categorized, unsure, stopped }: AiProgress): string {
	const start = stopped ? 'Stopped. ' : '';
	if (done === 0) return stopped ? 'Stopped' : 'There were no new kinds of rows to look at';
	const sorted = `The AI categorized ${count(categorized + unsure, 'row')}`;
	const check = unsure > 0 ? `, ${formatNumber(unsure)} of them to check` : '';
	const open = done - categorized - unsure;
	const rest = open > 0 ? `. Nothing fits ${count(open, 'row')}` : '';
	return start + sorted + check + rest;
}

/** Memory comes in powers of two, so 17,179,869,184 bytes are “16 GB”. */
export const formatMemory = (bytes: number) => `${Math.round(bytes / 2 ** 30)} GB`;

/** Says what the recommendation is based on. */
export function describeComputer({ memory, isAccelerated }: AiStatus): string {
	const chip = isAccelerated
		? 'its graphics chip speeds up the AI'
		: 'the AI runs on its processor, where smaller models are much faster';
	return `This computer has ${formatMemory(memory)} of memory, and ${chip}.`;
}

/** What speaks against a model on this computer, if anything does. */
export function describeFit({ fit }: ModelStatus): string | null {
	if (fit === 'tooLarge') return 'Too large for this computer.';
	if (fit === 'slow') return 'Slow on this computer.';
	return null;
}
