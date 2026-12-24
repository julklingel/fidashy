import { invoke } from '@tauri-apps/api/core';

type ErrorKind = 'invalid' | 'notFound' | 'processing' | 'database' | 'io' | 'internal';

/** An error reported by the Rust side. The message can be shown to the user. */
export class ApiError extends Error {
	constructor(
		readonly kind: ErrorKind,
		message: string
	) {
		super(message);
		this.name = 'ApiError';
	}
}

export async function call<T>(command: string, args?: Record<string, unknown>): Promise<T> {
	try {
		return await invoke<T>(command, args);
	} catch (error) {
		if (typeof error === 'object' && error !== null && 'kind' in error && 'message' in error) {
			throw new ApiError(error.kind as ErrorKind, String(error.message));
		}
		throw new ApiError('internal', String(error));
	}
}

export function messageOf(error: unknown): string {
	return error instanceof Error ? error.message : String(error);
}
