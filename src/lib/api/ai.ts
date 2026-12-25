import { Channel } from '@tauri-apps/api/core';
import { call } from './client.ts';

/** Mirrors `ai/model.rs` in `src-tauri/src`. */

/** The AI model that runs on this computer. All sizes are in bytes. */
export interface ModelStatus {
	name: string;
	isInstalled: boolean;
	/** Size of the download. */
	size: number;
	/** What is already here from a download that was stopped. */
	downloaded: number;
	/** Memory that the model takes while it runs. */
	neededMemory: number;
	/** Memory of this computer. */
	memory: number;
	/** Whether other apps still have enough memory while the model runs. */
	hasEnoughMemory: boolean;
}

export interface Progress {
	done: number;
	total: number;
}

export const ai = {
	status: () => call<ModelStatus>('ai_model_status'),
	/** Continues a download that was stopped. Returns false if this one was stopped, too. */
	download: (onProgress: (progress: Progress) => void) =>
		call<boolean>('download_ai_model', { onProgress: new Channel(onProgress) }),
	remove: () => call<void>('remove_ai_model'),
	/** Stops a download or a run. What is done so far stays. */
	stop: () => call<void>('stop_ai')
};
