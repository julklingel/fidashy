import { emit, listen } from '@tauri-apps/api/event';

/** The main window makes all changes to the database, and tells the other windows about them. */
const TABLES_CHANGED = 'tables-changed';

export const announceChanges = () => emit(TABLES_CHANGED);

/** Returns a function that stops listening. */
export function onChanges(listener: () => void): () => void {
	const listening = listen(TABLES_CHANGED, listener);
	return () => void listening.then((stop) => stop());
}
