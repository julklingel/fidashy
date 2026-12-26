import { beforeEach, expect, it, vi } from 'vitest';
import type { ChatReply, ChatRequest, ChatStep } from '#lib/api/index.ts';
import type { Ai } from '#lib/features/ai/ai.svelte.ts';
import { Conversation, Conversations, type ChatHost } from './conversation.svelte.ts';

const ask = vi.hoisted(() => vi.fn());
vi.mock('#lib/api/index.ts', () => ({
	chat: { ask },
	messageOf: (error: Error) => error.message
}));

const ai = { help: (work: () => Promise<unknown>) => work() } as unknown as Ai;
const undo = vi.fn(async () => {});
const host = {
	setPeriod: vi.fn(async () => undo),
	setFilters: vi.fn(async () => undo)
} satisfies ChatHost;
const source = { table: 'payments', dateColumn: null };

const answer = (reply: ChatReply | null) =>
	ask.mockImplementationOnce(
		async (_request: ChatRequest, _version: number, onStep: (step: ChatStep) => void) => {
			onStep('readTable');
			onStep('query');
			return reply;
		}
	);

const text = (text: string): ChatReply => ({ action: text, outcome: { type: 'text', text } });

beforeEach(() => void vi.clearAllMocks());

it('sends the last questions along, but only those with an answer', async () => {
	const conversation = new Conversation();
	for (const reply of [text('a'), null, text('b'), text('c'), text('d'), text('e')]) {
		answer(reply);
		await conversation.ask(` ${reply?.action} `, source, 1, ai, host);
	}
	const [request] = ask.mock.lastCall as [ChatRequest];
	expect(request.text).toBe('e');
	expect(request.earlier).toEqual(['b', 'c', 'd'].map((text) => ({ text, action: text })));
	expect(conversation.turns[1]?.reply).toBeNull();
	expect(conversation.running).toBe(false);
	expect(conversation.turns[0]?.steps.map(({ name }) => name)).toEqual(['readTable', 'query']);
	expect(conversation.turns[0]?.steps.every(({ milliseconds }) => milliseconds !== null)).toBe(
		true
	);
});

it('changes the dashboard, and undoes it', async () => {
	const conversation = new Conversation();
	answer({ action: '', outcome: { type: 'setPeriod', period: '2025' } });
	await conversation.ask('only 2025', source, 1, ai, host);
	expect(host.setPeriod).toHaveBeenCalledWith('2025');
	const [turn] = conversation.turns;
	await turn?.revert();
	expect(undo).toHaveBeenCalledOnce();
	expect(turn?.undone).toBe(true);
	await turn?.revert();
	expect(undo).toHaveBeenCalledOnce();
});

it('shows what went wrong', async () => {
	const conversation = new Conversation();
	conversation.draft = 'first';
	ask.mockRejectedValueOnce(new Error('no'));
	await conversation.ask('first', source, 1, ai, host);
	expect(conversation.turns[0]?.error).toBe('no');
	expect(conversation.draft).toBe('');
	await conversation.ask('  ', source, 1, ai, host);
	expect(conversation.turns).toHaveLength(1);
	conversation.clear();
	expect(conversation.turns).toEqual([]);
});

it('keeps a conversation for each element and table', () => {
	const all = new Conversations();
	expect(all.get('1', 'a')).toBe(all.get('1', 'a'));
	expect(all.get('1', 'a')).not.toBe(all.get('1', 'b'));
});
