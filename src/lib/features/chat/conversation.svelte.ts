import { createContext } from 'svelte';
import {
	chat,
	messageOf,
	type ChatReply,
	type ChatRequest,
	type ChatStep,
	type Filter,
	type Period
} from '#lib/api/index.ts';
import type { Ai } from '#lib/features/ai/ai.svelte.ts';

/** Questions before these say little about the next one. */
const EARLIER = 3;

/** What a conversation can change around it. Each change returns how to undo it. */
export interface ChatHost {
	/** `null` shows all dates. */
	setPeriod: (period: Period | null) => Promise<Undo>;
	/** Replaces filters on the same columns. No filters at all show all rows. */
	setFilters: (filters: Filter[]) => Promise<Undo>;
}

export type Undo = () => Promise<void>;

/** A step, and how long it took if it is over. */
interface Step {
	name: ChatStep;
	start: number;
	milliseconds: number | null;
}

/** A question with what came of it. */
export class Turn {
	readonly id = crypto.randomUUID();
	steps = $state.raw<Step[]>([]);
	reply = $state.raw<ChatReply | null>(null);
	error = $state<string | null>(null);
	/** Neither answered nor stopped yet. */
	running = $state(true);
	/** Set while the change that was asked for can be undone. */
	undo = $state.raw<Undo | null>(null);
	undone = $state(false);

	constructor(readonly text: string) {}

	begin(name: ChatStep) {
		this.#endStep();
		this.steps = [...this.steps, { name, start: performance.now(), milliseconds: null }];
	}

	end() {
		this.#endStep();
		this.running = false;
	}

	#endStep() {
		const now = performance.now();
		this.steps = this.steps.map((step) =>
			step.milliseconds === null ? { ...step, milliseconds: now - step.start } : step
		);
	}

	async revert() {
		const { undo } = this;
		if (!undo) return;
		this.undo = null;
		try {
			await undo();
			this.undone = true;
		} catch (error) {
			this.undo = undo;
			this.error = messageOf(error);
		}
	}
}

type Source = Omit<ChatRequest, 'text' | 'earlier'>;

/** Questions about a table and their answers. */
export class Conversation {
	turns = $state.raw<Turn[]>([]);
	/** What the user is writing. */
	draft = $state('');

	get running(): boolean {
		return this.turns.at(-1)?.running ?? false;
	}

	/** Does nothing but tell the user if the AI is busy or missing. */
	async ask(text: string, source: Source, version: number, ai: Ai, host: ChatHost) {
		const question = text.trim();
		if (question === '') return;
		await ai.help(async () => {
			const earlier = this.turns
				.flatMap(({ text, reply }) => (reply ? [{ text, action: reply.action }] : []))
				.slice(-EARLIER);
			const turn = new Turn(question);
			this.turns = [...this.turns, turn];
			if (this.draft.trim() === question) this.draft = '';
			try {
				const reply = await chat.ask({ ...source, text: question, earlier }, version, (step) =>
					turn.begin(step)
				);
				if (reply) turn.undo = await carryOut(reply, host);
				turn.reply = reply;
			} catch (error) {
				turn.error = messageOf(error);
			} finally {
				turn.end();
			}
			return null;
		});
	}

	clear() {
		if (!this.running) this.turns = [];
	}
}

async function carryOut({ outcome }: ChatReply, host: ChatHost): Promise<Undo | null> {
	if (outcome.type === 'setPeriod') return host.setPeriod(outcome.period);
	if (outcome.type === 'setFilters') return host.setFilters(outcome.filters);
	return null;
}

/** All conversations since the app was opened, so that none is lost when the user looks at something else. */
export class Conversations {
	#all = new Map<string, Conversation>();

	/** `table` is part of the key, because answers about another one would only confuse. */
	get(id: string, table: string): Conversation {
		const key = `${id}/${table}`;
		let conversation = this.#all.get(key);
		if (!conversation) {
			conversation = new Conversation();
			this.#all.set(key, conversation);
		}
		return conversation;
	}
}

export const [useConversations, provideConversations] = createContext<Conversations>();
