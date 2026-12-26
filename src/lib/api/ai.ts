import { Channel } from '@tauri-apps/api/core';
import { call } from './client.ts';

/** Mirrors `ai/model.rs` in `src-tauri/src`. */

/** The AI models that can run on this computer. All sizes are in bytes. */
export interface AiStatus {
	/** From small to large. */
	models: ModelStatus[];
	/** Id of the model that does the work. Missing if none is installed. */
	chosen: string | null;
	/** Id of the model that suits this computer best. Missing if it is too small for all of them. */
	recommended: string | null;
	/** Memory of this computer. */
	memory: number;
	/** Whether a graphics chip runs the model, which is many times faster. */
	isAccelerated: boolean;
}

export interface ModelStatus {
	id: string;
	name: string;
	description: string;
	isInstalled: boolean;
	/** Size of the download. */
	size: number;
	/** What is already here from a download that was stopped. */
	downloaded: number;
	/** Memory that the model takes while it runs. */
	neededMemory: number;
	/** `slow` without a graphics chip, `tooLarge` if other apps would run out of memory. */
	fit: 'good' | 'slow' | 'tooLarge';
}

export interface Progress {
	done: number;
	total: number;
}

export const ai = {
	status: () => call<AiStatus>('ai_status'),
	/** Continues a download that was stopped. Returns false if this one was stopped, too. */
	download: (id: string, onProgress: (progress: Progress) => void) =>
		call<boolean>('download_ai_model', { id, onProgress: new Channel(onProgress) }),
	/** Lets another model do the work from now on. */
	choose: (id: string) => call<void>('choose_ai_model', { id }),
	remove: (id: string) => call<void>('remove_ai_model', { id }),
	/** Stops a download or a run. What is done so far stays. */
	stop: () => call<void>('stop_ai')
};
