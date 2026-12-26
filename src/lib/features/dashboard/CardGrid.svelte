<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { Attachment } from 'svelte/attachments';
	import type { Chart, ChartPlace } from '#lib/api/index.ts';
	import { dragInside } from '#lib/drag.ts';
	import { cn } from '#lib/utils.ts';
	import { bottom, COLUMNS, move, nudge, resize, sizesOf, type Direction } from './grid.ts';

	const GAP = 12;
	const ROW = 40;

	interface Props {
		charts: Chart[];
		/** The area that scrolls while dragging. */
		scroller: HTMLElement | undefined;
		card: Snippet<[Chart, Attachment<HTMLElement>, (event: KeyboardEvent) => void]>;
		onarrange: (places: ChartPlace[]) => void;
	}

	/** Cards that can be moved and resized. Other cards make room while dragging. */
	let { charts, scroller, card, onarrange }: Props = $props();

	let width = $state(0);
	/** The card that follows the pointer, and where all cards would go. */
	let drag = $state.raw<{
		id: string;
		mode: 'move' | 'resize';
		dx: number;
		dy: number;
		places: ChartPlace[];
	} | null>(null);

	const cell = $derived({ x: (width + GAP) / COLUMNS, y: ROW + GAP });
	const places = $derived(drag?.places ?? charts);
	const byId = $derived(new Map(places.map(({ id, place }) => [id, place])));

	/** Position in pixels. The dragged card is where the pointer is, not on the grid. */
	function box(chart: Chart) {
		const isDragged = drag?.id === chart.id;
		const place = isDragged ? chart.place : (byId.get(chart.id) ?? chart.place);
		const [dx, dy] = isDragged && drag ? [drag.dx, drag.dy] : [0, 0];
		const isMoved = drag?.mode === 'move';
		return {
			left: place.x * cell.x + (isMoved ? dx : 0),
			top: place.y * cell.y + (isMoved ? dy : 0),
			width: Math.max(place.width * cell.x - GAP + (isMoved ? 0 : dx), cell.x),
			height: Math.max(place.height * cell.y - GAP + (isMoved ? 0 : dy), cell.y)
		};
	}

	const target = $derived(drag && byId.get(drag.id));

	const resizeTo = ({ id, spec }: Chart, width: number, height: number) =>
		resize(charts, id, { width, height }, sizesOf(spec.kind).min);

	function handle(chart: Chart, mode: 'move' | 'resize') {
		return dragInside(() => scroller, {
			onstart: () => (drag = { id: chart.id, mode, dx: 0, dy: 0, places: charts }),
			onmove: (dx, dy) => {
				const { x, y, width, height } = chart.place;
				const [columns, rows] = [Math.round(dx / cell.x), Math.round(dy / cell.y)];
				const places =
					mode === 'move'
						? move(charts, chart.id, x + columns, y + rows)
						: resizeTo(chart, width + columns, height + rows);
				drag = { id: chart.id, mode, dx, dy, places };
			},
			onend: () => {
				if (drag) onarrange(drag.places);
				drag = null;
			},
			oncancel: () => (drag = null)
		});
	}

	const directions: Record<string, Direction> = {
		ArrowLeft: 'left',
		ArrowRight: 'right',
		ArrowUp: 'up',
		ArrowDown: 'down'
	};

	function moveWithKey(chart: Chart, event: KeyboardEvent) {
		const direction = directions[event.key];
		if (!direction) return;
		event.preventDefault();
		if (!event.shiftKey) return onarrange(nudge(charts, chart.id, direction));
		const { width, height } = chart.place;
		const change = direction === 'right' || direction === 'down' ? 1 : -1;
		const isWidth = direction === 'left' || direction === 'right';
		onarrange(resizeTo(chart, width + (isWidth ? change : 0), height + (isWidth ? 0 : change)));
	}
</script>

<div
	class="relative"
	bind:clientWidth={width}
	style:height="{bottom(places) * cell.y - (places.length > 0 ? GAP : 0)}px"
>
	{#if target}
		<div
			class="absolute rounded-lg bg-accent"
			style:left="{target.x * cell.x}px"
			style:top="{target.y * cell.y}px"
			style:width="{target.width * cell.x - GAP}px"
			style:height="{target.height * cell.y - GAP}px"
		></div>
	{/if}
	{#if width > 0}
		{#each charts as chart (chart.id)}
			{const position = $derived(box(chart))}
			{const isDragged = $derived(drag?.id === chart.id)}
			<div
				class={cn(
					'group/chart absolute',
					isDragged ? 'z-10 opacity-90 shadow-lg' : drag && 'transition-[left,top] duration-150'
				)}
				style:left="{position.left}px"
				style:top="{position.top}px"
				style:width="{position.width}px"
				style:height="{position.height}px"
			>
				{@render card(chart, handle(chart, 'move'), (event) => moveWithKey(chart, event))}
				<div
					class="absolute right-0 bottom-0 size-5 cursor-nwse-resize touch-none rounded-br-lg opacity-0 transition-opacity group-hover/chart:opacity-100 after:absolute after:right-1.5 after:bottom-1.5 after:size-2 after:border-r-2 after:border-b-2 after:border-muted-foreground"
					aria-hidden="true"
					{@attach handle(chart, 'resize')}
				></div>
			</div>
		{/each}
	{/if}
</div>
