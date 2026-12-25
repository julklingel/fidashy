import { emit, emitTo, listen } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';

/** The main window tells the other windows about changes to the database, also about their own. */
const TABLES_CHANGED = 'tables-changed';
/** Other windows can only change values. They tell the main window, which tells the others. */
const VALUES_CHANGED = 'values-changed';

/** `by` is the label of the window that made the change, or `null` for the main window. */
export const announceChanges = (by: string | null) => emit(TABLES_CHANGED, by);

export const reportChangedValues = () => emitTo('main', VALUES_CHANGED, getCurrentWindow().label);

/** Calls the listener for changes by other windows. Returns a function that stops listening. */
export const onChanges = (listener: () => void) =>
	listenTo(TABLES_CHANGED, (by) => {
		if (by !== getCurrentWindow().label) listener();
	});

/** For the main window. Passes on which window has changed values. */
export const onReportedValues = (listener: (by: string) => void) =>
	listenTo(VALUES_CHANGED, (by) => by !== null && listener(by));

function listenTo(event: string, listener: (by: string | null) => void): () => void {
	const listening = listen<string | null>(event, ({ payload }) => listener(payload));
	return () => void listening.then((stop) => stop());
}
