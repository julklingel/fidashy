import { WebviewWindow } from '@tauri-apps/api/webviewWindow';

interface WindowOptions {
	/** Decides which capability in `src-tauri` the window has. */
	label: string;
	url: string;
	title: string;
	width: number;
	height: number;
	minWidth: number;
	minHeight: number;
}

/** Opens a window, or shows the one that already has this label. */
export async function openWindow({ label, ...options }: WindowOptions): Promise<void> {
	const existing = await WebviewWindow.getByLabel(label);
	if (existing) {
		await existing.unminimize();
		await existing.setFocus();
		return;
	}
	const opened = new WebviewWindow(label, options);
	await new Promise<void>((done, fail) => {
		void opened.once('tauri://created', () => done());
		void opened.once('tauri://error', ({ payload }) => fail(new Error(String(payload))));
	});
}
