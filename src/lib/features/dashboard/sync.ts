import { emit, listen, TauriEvent } from '@tauri-apps/api/event';
import { getCurrentWindow } from '@tauri-apps/api/window';
import type { Spotlight, SpotlightState } from './spotlight.svelte.ts';

/**
 * Keeps the windows that show charts of the same dashboard in step. They are equals, so this also
 * works while the main window shows something else.
 */

const SPOTLIGHT_MOVED = 'spotlight-moved';
/** A new window asks the others what is selected. */
const SPOTLIGHT_WANTED = 'spotlight-wanted';
const BOARD_CHANGED = 'board-changed';

interface Message<T> {
	/** The label of the window that sent it. */
	from: string;
	dashboardId: string;
	content: T;
}

const send = <T>(event: string, dashboardId: string, content: T) =>
	emit(event, { from: getCurrentWindow().label, dashboardId, content } satisfies Message<T>);

/** Only hears other windows, although events also reach the window that sent them. */
const hear = <T>(event: string, dashboardId: string, listener: (content: T) => void) =>
	listen<Message<T>>(event, ({ payload }) => {
		if (payload.dashboardId !== dashboardId || payload.from === getCurrentWindow().label) return;
		listener(payload.content);
	});

export const announceSpotlight = (dashboardId: string, state: SpotlightState) =>
	send(SPOTLIGHT_MOVED, dashboardId, state);

/** Follows the pointer and the clicks in other windows. Returns a function that stops it. */
export function followSpotlight(dashboardId: string, spotlight: Spotlight): () => void {
	const listening = Promise.all([
		hear<SpotlightState>(SPOTLIGHT_MOVED, dashboardId, (state) => spotlight.follow(state)),
		hear<null>(SPOTLIGHT_WANTED, dashboardId, () => {
			if (spotlight.state.kept.length > 0) void announceSpotlight(dashboardId, spotlight.state);
		}),
		// The pointer never leaves a chart whose window is closed with the keyboard.
		listen(TauriEvent.WINDOW_DESTROYED, () =>
			spotlight.follow({ ...spotlight.state, preview: null })
		)
	]);
	void listening.then(() => send(SPOTLIGHT_WANTED, dashboardId, null));
	return () => void listening.then((stops) => stops.forEach((stop) => stop()));
}

/** Tells the other windows that charts, filters or dates of the dashboard have changed. */
export const announceBoard = (dashboardId: string) => send(BOARD_CHANGED, dashboardId, null);

/** Returns a function that stops listening. */
export function onBoardChanges(dashboardId: string, listener: () => void): () => void {
	const listening = hear<null>(BOARD_CHANGED, dashboardId, listener);
	return () => void listening.then((stop) => stop());
}
