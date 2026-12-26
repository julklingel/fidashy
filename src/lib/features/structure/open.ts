import { resolve } from '$app/paths';
import type { Structure } from '#lib/api/index.ts';

const LAST = 'last-structure';

export const structureLink = (id: string) =>
	`${resolve('/structure')}?id=${encodeURIComponent(id)}`;

export const rememberOpen = (id: string) => localStorage.setItem(LAST, id);

/** The structure that was open last, or the first one. */
export function lastOpen(all: Structure[]): Structure | undefined {
	const id = localStorage.getItem(LAST);
	return all.find((structure) => structure.id === id) ?? all[0];
}
