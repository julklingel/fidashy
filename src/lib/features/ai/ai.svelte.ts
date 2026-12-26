import { createContext } from 'svelte';
import { toast } from 'svelte-sonner';
import {
	ai as api,
	categories,
	messageOf,
	type AiProgress,
	type AiStatus,
	type ModelStatus,
	type Progress
} from '#lib/api/index.ts';
import type { CategoryDraft } from '#lib/features/categorize/draft.svelte.ts';
import { describeRun } from './describe.ts';

/** Charts and rows are read again after this time at the earliest while a run goes on. */
const REFRESH_MS = 3000;

/**
 * The AI models and what the chosen one is doing, shared by the whole window. A download or a run goes on when
 * the user opens something else.
 */
export class Ai {
	status = $state.raw<AiStatus | null>(null);
	/** The model that is being downloaded. */
	download = $state.raw<({ id: string } & Progress) | null>(null);
	run = $state.raw<{ table: string; progress: AiProgress | null } | null>(null);
	/** The category table that the model suggests categories for. */
	suggesting = $state.raw<{ list: string; table: string; found: number } | null>(null);
	/** Whether a form waits for the model, such as for a formula. */
	helping = $state(false);
	/** Grows when a run has saved more categories. */
	version = $state(0);
	stopping = $state(false);
	/** Whether the dialog about the models is open. */
	configuring = $state(false);

	/** `onfinished` is called after a run, when all its changes are saved. */
	constructor(readonly onfinished: () => void) {}

	/** Whether there is a model that can do the work. */
	get isInstalled(): boolean {
		return this.status !== null && this.status.chosen !== null;
	}

	get busy(): boolean {
		return this.download !== null || this.run !== null || this.suggesting !== null || this.helping;
	}

	async refresh() {
		try {
			this.status = await api.status();
		} catch (error) {
			toast.error(messageOf(error));
		}
	}

	async fetchModel({ id, name, downloaded, size }: ModelStatus) {
		if (this.busy) return;
		this.download = { id, done: downloaded, total: size };
		try {
			const finished = await api.download(id, (progress) => (this.download = { id, ...progress }));
			if (finished) {
				// Whoever downloads a model wants to work with it.
				await api.choose(id);
				toast.success(`${name} is ready`);
			}
		} catch (error) {
			toast.error(messageOf(error));
		} finally {
			this.download = null;
			this.stopping = false;
			await this.refresh();
		}
	}

	async chooseModel(id: string) {
		await this.#change(api.choose(id));
	}

	async removeModel(id: string) {
		await this.#change(api.remove(id));
	}

	async #change(change: Promise<void>) {
		try {
			await change;
		} catch (error) {
			toast.error(messageOf(error));
		}
		await this.refresh();
	}

	/** Lets the model sort the rows of a table that have no category. */
	async categorize(table: string) {
		if (this.busy) return;
		this.run = { table, progress: null };
		let refreshed = Date.now();
		try {
			const result = await categories.runAi(table, (progress) => {
				this.run = { table, progress };
				if (Date.now() - refreshed < REFRESH_MS) return;
				refreshed = Date.now();
				this.version += 1;
			});
			toast.success(describeRun(result));
		} catch (error) {
			toast.error(messageOf(error));
		} finally {
			this.run = null;
			this.stopping = false;
			this.version += 1;
			this.onfinished();
		}
	}

	/** Adds categories that fit the rows of a table to a draft, for the user to refine. */
	async suggest(list: string, table: string, draft: CategoryDraft) {
		if (!this.#isReady()) return;
		let found = 0;
		this.suggesting = { list, table, found };
		try {
			const finished = await categories.suggest(
				table,
				$state.snapshot(draft.content),
				(category) => {
					draft.add(category);
					found += 1;
					this.suggesting = { list, table, found };
				}
			);
			if (found > 0) toast.success('Change the suggestions as you like, then save them.');
			else if (finished) toast.info('The AI has no more categories to suggest.');
		} catch (error) {
			toast.error(messageOf(error));
		} finally {
			this.suggesting = null;
			this.stopping = false;
		}
	}

	/**
	 * Lets the model do something for a form that is open. Returns `null` if there is no result,
	 * because it failed, was stopped, or the model is not there yet. The user knows about it then.
	 */
	async help<T>(work: () => Promise<T | null>): Promise<T | null> {
		if (!this.#isReady()) return null;
		this.helping = true;
		try {
			return await work();
		} catch (error) {
			toast.error(messageOf(error));
			return null;
		} finally {
			this.helping = false;
			this.stopping = false;
		}
	}

	/** Offers to download the model if it is missing. */
	#isReady(): boolean {
		if (this.busy) toast.info('The AI model is busy with something else.');
		else if (!this.isInstalled) this.configuring = true;
		else return true;
		return false;
	}

	async stop() {
		this.stopping = true;
		try {
			await api.stop();
		} catch (error) {
			this.stopping = false;
			toast.error(messageOf(error));
		}
	}
}

export const [useAi, provideAi] = createContext<Ai>();
