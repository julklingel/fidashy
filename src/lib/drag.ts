import type { Attachment } from 'svelte/attachments';

/** Moving less than this is a click, not a drag. */
const THRESHOLD = 4;
/** Dragging this close to the edge of the scroll area scrolls it. */
const SCROLL_ZONE = 48;
const SCROLL_STEP = 16;

interface DragHandlers {
	onstart: () => void;
	/** Gets the distance from where the drag started, including what was scrolled since. */
	onmove: (dx: number, dy: number) => void;
	onend: () => void;
	oncancel: () => void;
}

/**
 * Reports drags with the mouse, a pen or a finger inside a scroll area. Native drag and drop is no
 * option, because Tauri uses it for files. Buttons and labels inside the element keep working.
 */
export function dragInside(
	scroller: () => HTMLElement | undefined,
	{ onstart, onmove, onend, oncancel }: DragHandlers
): Attachment<HTMLElement> {
	return (node) => {
		let start: { pointer: number; x: number; y: number; scroll: number } | null = null;
		let last = { x: 0, y: 0 };
		let dragging = false;
		let frame = 0;

		const scrolled = () => scroller()?.scrollTop ?? 0;

		function report() {
			if (start) onmove(last.x - start.x, last.y - start.y + scrolled() - start.scroll);
		}

		/** Keeps scrolling while the pointer rests at the edge. */
		function autoScroll() {
			const area = scroller();
			if (area) {
				const { top, bottom } = area.getBoundingClientRect();
				const before = area.scrollTop;
				if (last.y < top + SCROLL_ZONE) area.scrollTop -= SCROLL_STEP;
				if (last.y > bottom - SCROLL_ZONE) area.scrollTop += SCROLL_STEP;
				if (area.scrollTop !== before) report();
			}
			frame = requestAnimationFrame(autoScroll);
		}

		function down(event: PointerEvent) {
			if (event.button !== 0 || event.ctrlKey || start) return;
			const button = (event.target as Element).closest('button');
			if (button && button !== node) return;
			start = { pointer: event.pointerId, x: event.clientX, y: event.clientY, scroll: scrolled() };
		}

		function move(event: PointerEvent) {
			if (event.pointerId !== start?.pointer) return;
			// The button was released outside before the drag began.
			if (event.buttons === 0) return finish(oncancel);
			last = { x: event.clientX, y: event.clientY };
			if (!dragging) {
				if (Math.hypot(last.x - start.x, last.y - start.y) < THRESHOLD) return;
				dragging = true;
				// Not earlier, because a label inside the element would lose its click.
				node.setPointerCapture(event.pointerId);
				onstart();
				frame = requestAnimationFrame(autoScroll);
			}
			report();
		}

		function finish(done: () => void) {
			start = null;
			if (!dragging) return;
			dragging = false;
			cancelAnimationFrame(frame);
			// The browser sends a click after the drag, which nobody meant.
			node.addEventListener('click', ignore, { capture: true, once: true });
			setTimeout(() => node.removeEventListener('click', ignore, { capture: true }));
			done();
		}

		const ignore = (click: MouseEvent) => {
			click.preventDefault();
			click.stopPropagation();
		};
		const up = (event: PointerEvent) => {
			if (event.pointerId === start?.pointer) finish(onend);
		};
		const cancel = (event: PointerEvent) => {
			if (event.pointerId === start?.pointer) finish(oncancel);
		};
		const key = (event: KeyboardEvent) => {
			if (event.key === 'Escape' && dragging) finish(oncancel);
		};

		node.addEventListener('pointerdown', down);
		// The pointer can leave small handles before the drag begins.
		window.addEventListener('pointermove', move);
		window.addEventListener('pointerup', up);
		window.addEventListener('pointercancel', cancel);
		window.addEventListener('keydown', key);
		return () => {
			cancelAnimationFrame(frame);
			node.removeEventListener('pointerdown', down);
			window.removeEventListener('pointermove', move);
			window.removeEventListener('pointerup', up);
			window.removeEventListener('pointercancel', cancel);
			window.removeEventListener('keydown', key);
		};
	};
}
