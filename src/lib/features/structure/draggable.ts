import type { Attachment } from 'svelte/attachments';

/** Moving less than this is a click, not a drag. */
const THRESHOLD = 4;

interface DragHandlers {
	onstart: () => void;
	/** Gets the distance from where the drag started. */
	onmove: (dx: number, dy: number) => void;
	onend: () => void;
}

/**
 * Reports drags with the mouse, a pen or a finger. Native drag and drop is no option, because
 * Tauri uses it for files. Buttons inside the element keep working, and links are only followed
 * without a drag.
 */
export function draggable({ onstart, onmove, onend }: DragHandlers): Attachment<HTMLElement> {
	return (node) => {
		let start: { id: number; x: number; y: number } | null = null;
		let dragging = false;

		function down(event: PointerEvent) {
			if (event.button !== 0 || event.ctrlKey) return;
			if ((event.target as Element).closest('button')) return;
			start = { id: event.pointerId, x: event.clientX, y: event.clientY };
		}

		function move(event: PointerEvent) {
			if (event.pointerId !== start?.id) return;
			const dx = event.clientX - start.x;
			const dy = event.clientY - start.y;
			if (!dragging) {
				if (Math.hypot(dx, dy) < THRESHOLD) return;
				dragging = true;
				node.setPointerCapture(event.pointerId);
				onstart();
			}
			onmove(dx, dy);
		}

		function up(event: PointerEvent) {
			if (event.pointerId !== start?.id) return;
			start = null;
			if (!dragging) return;
			dragging = false;
			// The browser sends a click after the drag, which must not open the link.
			const ignore = (click: MouseEvent) => {
				click.preventDefault();
				click.stopPropagation();
			};
			node.addEventListener('click', ignore, { capture: true, once: true });
			setTimeout(() => node.removeEventListener('click', ignore, { capture: true }));
			onend();
		}

		// Leaving before the drag begins would otherwise keep `start` until the next press.
		function leave() {
			if (!dragging) start = null;
		}

		const listeners = {
			pointerdown: down,
			pointermove: move,
			pointerup: up,
			pointercancel: up,
			pointerleave: leave
		};
		for (const [type, listener] of Object.entries(listeners)) {
			node.addEventListener(type, listener as EventListener);
		}
		return () => {
			for (const [type, listener] of Object.entries(listeners)) {
				node.removeEventListener(type, listener as EventListener);
			}
		};
	};
}
