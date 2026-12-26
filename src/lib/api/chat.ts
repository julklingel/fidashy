import { Channel } from '@tauri-apps/api/core';
import { call } from './client.ts';
import type { Aggregate, Grain } from './dashboards.ts';
import type { Filter, Period } from './filters.ts';

/** Mirrors `chat/model.rs` in `src-tauri/src`. */

export interface ChatRequest {
	table: string;
	text: string;
	/** The dates that a period is about. The first column with dates if missing. */
	dateColumn: string | null;
	/** The questions before, oldest first and as in `ChatReply`, so that “and in 2024?” makes sense. */
	earlier: string[];
}

/** What is being done for an answer, in this order. */
export type ChatStep = 'readTable' | 'prepareModel' | 'understand' | 'query';

export interface ChatReply {
	/** The question that was answered. It is longer if the user left something out. */
	question: string;
	outcome: ChatOutcome;
}

/** Changes are only described. Whoever asked carries them out. */
export type ChatOutcome =
	| ({ type: 'values' } & ChatValues)
	| ({ type: 'rows' } & ChatRows)
	| { type: 'setPeriod'; period: Period | null }
	| { type: 'setFilters'; filters: Filter[] }
	| { type: 'categorize' }
	/** Written by the model, without looking at the data. */
	| { type: 'text'; text: string }
	/** Nothing in the column is like the value in the question. */
	| { type: 'unknown'; column: string; value: string; suggestions: string[] };

/** A number, or one for each group. */
export interface ChatValues {
	aggregate: Aggregate;
	/** Missing if rows are counted. */
	column: string | null;
	/** Which amounts count. Those that were paid are shown without their minus. */
	money: Money;
	/** Column of the groups. Missing for a single number. */
	per: string | null;
	/** If the groups are periods. They are in order of time then. */
	grain: Grain | null;
	lowestFirst: boolean;
	groups: ChatGroup[];
	/** Groups that did not fit. */
	hidden: number;
	source: ChatSource;
}

export type Money = 'paid' | 'received' | 'both';

export interface ChatGroup {
	/** Missing for empty cells, and for a single number. */
	label: string | null;
	/** Missing if there are no numbers to combine. */
	value: number | null;
}

export interface ChatRows {
	/** The column that the rows are sorted by. */
	column: string;
	sort: 'highest' | 'lowest' | 'newest' | 'oldest';
	columns: string[];
	rows: (string | null)[][];
	source: ChatSource;
}

/** Where a result comes from. */
export interface ChatSource {
	/** All rows that count fit these. */
	filters: Filter[];
	sql: string;
	milliseconds: number;
}

export const chat = {
	/**
	 * Answers a question about a table. `version` is another number after each change in the
	 * database. Returns `null` if `ai.stop` ended it.
	 */
	ask: (request: ChatRequest, version: number, onStep: (step: ChatStep) => void) =>
		call<ChatReply | null>('ask_about_table', { request, version, onStep: new Channel(onStep) })
};
