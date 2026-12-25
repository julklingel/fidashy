<script lang="ts">
	import ArrowDownIcon from '@lucide/svelte/icons/arrow-down';
	import ArrowUpIcon from '@lucide/svelte/icons/arrow-up';
	import SquareFunctionIcon from '@lucide/svelte/icons/square-function';
	import type { Snippet } from 'svelte';
	import type { HTMLAttributes } from 'svelte/elements';
	import type { Sort } from '#lib/api/index.ts';
	import * as ContextMenu from '#lib/components/ui/context-menu/index.ts';
	import { columnTypes } from '#lib/features/catalog/column-type.ts';
	import ColumnTypeIcon from '#lib/features/catalog/ColumnTypeIcon.svelte';
	import { formatNumber } from '#lib/format.ts';
	import type { ShownColumn } from './column-layout.ts';
	import type { TableView } from './table-view.svelte.ts';
	import { edges, RowScroller, visibleColumns } from './virtual.ts';

	interface Props {
		view: TableView;
		columns: ShownColumn[];
		onsort: (sort: Sort | null) => void;
		/** Columns whose cells are buttons. */
		editable?: ReadonlySet<string>;
		/** A click on the cell of an editable column. */
		onedit?: (index: number, cell: HTMLElement) => void;
		/** Items of the menu that a right click on the header opens, for the column that was clicked. */
		headerMenu?: Snippet<[string | null]>;
	}

	let { view, columns, onsort, editable, onedit, headerMenu }: Props = $props();

	const ROW_HEIGHT = 28;
	const HEADER_HEIGHT = 34;
	const OVERSCAN = 6;
	/** Extra pixels on both sides, so that a fast sideways scroll does not outrun the columns. */
	const COLUMN_OVERSCAN = 400;
	const MIN_WIDTH = 64;
	const defaultWidths = {
		text: 200,
		integer: 120,
		decimal: 130,
		boolean: 100,
		date: 120,
		timestamp: 180
	};

	let viewport = $state<HTMLDivElement>();
	let viewportWidth = $state(0);
	let viewportHeight = $state(0);
	let top = $state(0);
	let left = $state(0);
	/** Widths the user changed by dragging, by column name. */
	let resized = $state<Record<string, number>>({});
	/** The column whose header was clicked with the right button. `null` next to the columns. */
	let target = $state<string | null>(null);

	const widths = $derived(
		columns.map(
			(column) =>
				resized[column.name] ??
				// Room for the name, its icon and the sort arrow.
				Math.max(defaultWidths[column.type], Math.min(320, column.name.length * 7.5 + 60))
		)
	);
	const numberWidth = $derived(formatNumber(view.rowCount).length * 7.5 + 24);
	const columnEdges = $derived(edges(widths));
	const totalWidth = $derived(numberWidth + columnEdges[columnEdges.length - 1]!);
	const scroller = $derived(
		new RowScroller(view.rowCount, ROW_HEIGHT, Math.max(0, viewportHeight - HEADER_HEIGHT))
	);
	const position = $derived(scroller.clamp(top));
	const rows = $derived(scroller.visible(position, OVERSCAN));
	const shown = $derived(
		visibleColumns(
			columnEdges,
			left - COLUMN_OVERSCAN,
			viewportWidth - numberWidth + 2 * COLUMN_OVERSCAN
		)
	);
	const rowIndexes = $derived(
		Array.from({ length: Math.max(0, rows.end - rows.start) }, (_, index) => rows.start + index)
	);
	const visible = $derived(
		columns.slice(shown.start, shown.end).map((column, offset) => {
			const index = shown.start + offset;
			return { column, x: numberWidth + columnEdges[index]!, width: widths[index]! };
		})
	);

	// Loading rows is work outside of Svelte that follows what is on screen.
	$effect(() => view.show(rows));

	function onscroll() {
		if (!viewport) return;
		left = viewport.scrollLeft;
		// In a compressed table one scrollbar pixel spans many rows. Keep the exact position when
		// the event only echoes a movement made by `moveTo`.
		const expected = scroller.toScrollTop(position);
		if (Math.abs(viewport.scrollTop - expected) > 1.5) top = scroller.toTop(viewport.scrollTop);
	}

	function moveTo(next: number) {
		if (!viewport) return;
		top = scroller.clamp(next);
		viewport.scrollTop = scroller.toScrollTop(top);
	}

	function onwheel(event: WheelEvent) {
		if (!scroller.isCompressed || event.ctrlKey || event.shiftKey) return;
		if (Math.abs(event.deltaX) > Math.abs(event.deltaY)) return;
		event.preventDefault();
		const unit = event.deltaMode === WheelEvent.DOM_DELTA_LINE ? ROW_HEIGHT : 1;
		moveTo(position + event.deltaY * unit);
	}

	function onkeydown(event: KeyboardEvent) {
		if (event.target !== viewport) return;
		const page = scroller.viewportHeight - ROW_HEIGHT;
		const targets: Record<string, number> = {
			ArrowDown: position + ROW_HEIGHT,
			ArrowUp: position - ROW_HEIGHT,
			PageDown: position + page,
			PageUp: position - page,
			Home: 0,
			End: scroller.maxTop
		};
		const target = targets[event.key];
		if (target === undefined) return;
		event.preventDefault();
		moveTo(target);
	}

	/** Cycles through ascending, descending and the original order. */
	function toggleSort(column: string) {
		if (view.sort?.column !== column) onsort({ column, descending: false });
		else if (!view.sort.descending) onsort({ column, descending: true });
		else onsort(null);
	}

	function startResize(event: PointerEvent, name: string, width: number) {
		event.preventDefault();
		const handle = event.currentTarget as HTMLElement;
		const origin = event.clientX;
		handle.setPointerCapture(event.pointerId);
		const move = (moved: PointerEvent) => {
			resized[name] = Math.max(MIN_WIDTH, width + moved.clientX - origin);
		};
		handle.addEventListener('pointermove', move);
		handle.addEventListener(
			'lostpointercapture',
			() => handle.removeEventListener('pointermove', move),
			{ once: true }
		);
	}

	function titleOf({ name, type, formula }: ShownColumn) {
		const title = `${name} (${columnTypes[type].label})`;
		return formula ? `${title}\n= ${formula}` : title;
	}

	/** Scrolls sideways until a column is on screen. */
	export function reveal(name: string) {
		const index = columns.findIndex((column) => column.name === name);
		if (!viewport || index < 0) return;
		const start = columnEdges[index]!;
		const end = columnEdges[index + 1]!;
		const room = viewport.clientWidth - numberWidth;
		if (start < viewport.scrollLeft) viewport.scrollLeft = start;
		else if (end > viewport.scrollLeft + room) viewport.scrollLeft = Math.min(start, end - room);
	}

	/** Shows the first rows again, for example after sorting. */
	export function scrollToTop() {
		moveTo(0);
	}
</script>

{#snippet header(props: HTMLAttributes<HTMLElement>)}
	<div
		{...props}
		class="sticky top-0 z-20 border-b bg-sidebar text-xs"
		style:height="{HEADER_HEIGHT}px"
		role="row"
		oncontextmenucapture={() => (target = null)}
	>
		<div
			class="sticky left-0 z-10 h-full border-r bg-sidebar"
			style:width="{numberWidth}px"
			role="columnheader"
			aria-label="Row number"
		></div>
		{#each visible as { column, x, width } (column.name)}
			{const sorted = $derived(view.sort?.column === column.name ? view.sort : null)}
			<div
				class="absolute top-0 h-full border-r"
				style:left="{x}px"
				style:width="{width}px"
				role="columnheader"
				aria-sort={sorted ? (sorted.descending ? 'descending' : 'ascending') : 'none'}
			>
				<button
					class="flex size-full items-center gap-1.5 px-2 font-medium outline-none hover:bg-sidebar-accent focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:ring-inset"
					title={titleOf(column)}
					onclick={() => toggleSort(column.name)}
					oncontextmenu={() => (target = column.name)}
				>
					{#if column.formula}
						<SquareFunctionIcon class="size-3.5 shrink-0 text-primary" aria-label="Calculated" />
					{:else}
						<ColumnTypeIcon type={column.type} />
					{/if}
					<span class="truncate">{column.name}</span>
					{#if sorted}
						{const Arrow = $derived(sorted.descending ? ArrowDownIcon : ArrowUpIcon)}
						<Arrow class="ml-auto size-3.5 shrink-0 text-primary" />
					{/if}
				</button>
				<div
					class="absolute inset-y-0 -right-1 z-10 w-2 cursor-col-resize touch-none hover:bg-primary/50"
					role="presentation"
					onpointerdown={(event) => startResize(event, column.name, width)}
					ondblclick={() => delete resized[column.name]}
				></div>
			</div>
		{/each}
	</div>
{/snippet}

<!-- Focusable, so that it can be scrolled with the keyboard. -->
<div
	bind:this={viewport}
	bind:clientWidth={viewportWidth}
	bind:clientHeight={viewportHeight}
	class="relative min-h-0 flex-1 overflow-auto outline-none focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:ring-inset"
	role="grid"
	aria-label="Rows of {view.table}"
	aria-rowcount={view.rowCount}
	aria-colcount={columns.length}
	aria-busy={view.busy}
	tabindex="0"
	{onscroll}
	{onwheel}
	{onkeydown}
>
	<div
		class="relative"
		style:width="{totalWidth}px"
		style:height="{scroller.scrollHeight + HEADER_HEIGHT}px"
	>
		{#if headerMenu}
			<ContextMenu.Root>
				<ContextMenu.Trigger>
					{#snippet child({ props })}{@render header(props)}{/snippet}
				</ContextMenu.Trigger>
				<ContextMenu.Content class="w-56">{@render headerMenu(target)}</ContextMenu.Content>
			</ContextMenu.Root>
		{:else}
			{@render header({})}
		{/if}

		<!--
			Rows follow the vertical position, so only the ones on screen exist. Sideways the browser
			moves them together with the header. Doing that in a scroll event would lag behind it.
		-->
		<div
			class={['sticky text-xs transition-opacity', view.busy && 'opacity-50']}
			style:top="{HEADER_HEIGHT}px"
			style:height="0"
			data-selectable
		>
			{#each rowIndexes as index (index)}
				{const row = $derived(view.row(index))}
				<div
					class="absolute top-0 left-0 border-b hover:bg-muted/60"
					style:width="{Math.max(totalWidth, viewportWidth)}px"
					style:height="{ROW_HEIGHT}px"
					style:transform="translateY({index * ROW_HEIGHT - position}px)"
					style:contain="strict"
					role="row"
					aria-rowindex={index + 1}
				>
					{#each visible as { column, x, width } (column.name)}
						{const value = $derived(row?.[column.cell])}
						<div
							class={[
								'absolute top-0 h-full truncate border-r px-2 leading-7',
								columnTypes[column.type].numeric && 'text-right tabular-nums'
							]}
							style:left="{x}px"
							style:width="{width}px"
							role="gridcell"
							title={value}
						>
							{#if !row}
								<span class="inline-block h-2.5 w-2/3 rounded-sm bg-muted align-middle"></span>
							{:else if editable?.has(column.name)}
								<button
									class="-mx-2 block h-full w-[calc(100%+1rem)] truncate px-2 text-left outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:ring-inset"
									aria-label="{column.name} of row {index + 1}: {value ?? 'none'}"
									onclick={(event) => onedit?.(index, event.currentTarget)}
								>
									{#if value === null}<span class="text-muted-foreground">
											Choose…
										</span>{:else}{value}{/if}
								</button>
							{:else if value === null}
								<span class="text-muted-foreground/50">empty</span>
							{:else}
								{value}
							{/if}
						</div>
					{/each}
					<div
						class="sticky left-0 z-10 h-full border-r bg-background pr-2 text-right leading-7 text-muted-foreground tabular-nums select-none"
						style:width="{numberWidth}px"
						role="rowheader"
					>
						{formatNumber(index + 1)}
					</div>
				</div>
			{/each}
		</div>
	</div>
</div>
