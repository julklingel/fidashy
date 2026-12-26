<script lang="ts">
	import EllipsisIcon from '@lucide/svelte/icons/ellipsis';
	import type { Attachment } from 'svelte/attachments';
	import { toast } from 'svelte-sonner';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { messageOf, type Chart, type Filter } from '#lib/api/index.ts';
	import { buttonVariants } from '#lib/components/ui/button/index.ts';
	import * as Card from '#lib/components/ui/card/index.ts';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.ts';
	import { openRowsWindow } from '#lib/features/browse/rows-window.ts';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import type { PointRows } from '#lib/features/chart/drill.ts';
	import ChartView from '#lib/features/chart/ChartView.svelte';
	import { describeSpec, withFilters } from '#lib/features/chart/spec.ts';
	import { describeFilter } from '#lib/features/filter/operators.ts';
	import { cn } from '#lib/utils.ts';

	interface Props {
		chart: Chart;
		/** Filters of the dashboard, in addition to those of the chart. */
		filters: Filter[];
		/** Rows behind points of other charts, to show only those. */
		focus: PointRows | null;
		/** The point of this chart that limits the others. */
		selected: PointRows | null;
		/** Makes the header the handle for dragging. */
		drag: Attachment<HTMLElement>;
		onmovekey: (event: KeyboardEvent) => void;
		onedit: () => void;
		ondelete: () => void;
		/** The pointer is on another point, or on none. */
		onhover: (rows: PointRows | null) => void;
		onleave: () => void;
		/** A point was clicked. */
		onselect: (rows: PointRows) => void;
		/** The chart was clicked again. */
		onrelease: () => void;
	}

	let {
		chart,
		filters,
		focus,
		selected,
		drag,
		onmovekey,
		onedit,
		ondelete,
		onhover,
		onleave,
		onselect,
		onrelease
	}: Props = $props();

	const id = $props.id();
	const catalog = useCatalog();
	const title = $derived(chart.title || describeSpec(chart.spec));
	const spec = $derived(withFilters(chart.spec, filters));
	const table = $derived(catalog.get(chart.spec.table));
	/** Says which rows the chart shows, like “orders, shop is Rome”. */
	const source = $derived(
		[
			chart.spec.table,
			...(focus ? [`only “${focus.name}”`] : []),
			...chart.spec.filters.map((filter) => describeFilter(filter, table?.columns ?? []))
		].join(', ')
	);

	const description = $derived(
		selected ? `Filters by “${selected.name}” (click the chart to undo) · ${source}` : source
	);

	function showRows(rows: PointRows) {
		openRowsWindow({ ...rows, table: chart.spec.table }).catch((error) =>
			toast.error(messageOf(error))
		);
	}

	/** Whether the main button went down on the chart, and did not open its menu. */
	let pressed = false;

	/** Decides about a click before the chart gets it. */
	function click(event: MouseEvent) {
		// Buttons inside, such as those that sort a table, do their own thing.
		if ((event.target as Element).closest('button')) return;
		// Some systems also report a click at the end of a right click.
		if (pressed && !selected) return;
		event.stopPropagation();
		// Anywhere in a selected chart, a click undoes the selection.
		if (pressed) onrelease();
	}

	let visible = $state(false);

	const watchVisibility: Attachment<HTMLElement> = (node) => {
		const observer = new IntersectionObserver(
			([entry]) => (visible = entry?.isIntersecting ?? false),
			// Starts a little early, so that charts are often there when they scroll into view.
			{ rootMargin: '200px' }
		);
		observer.observe(node);
		return () => observer.disconnect();
	};
</script>

<Card.Root
	size="sm"
	class={cn('size-full', selected && 'ring-2 ring-primary')}
	onpointerleave={onleave}
	{@attach watchVisibility}
>
	<Card.Header class="cursor-grab touch-none active:cursor-grabbing" {@attach drag}>
		<!-- The arrow keys do what dragging does. -->
		<Card.Title class="truncate">
			<button
				type="button"
				class="pointer-events-none max-w-full truncate rounded-sm outline-none focus-visible:ring-2 focus-visible:ring-ring/50"
				aria-describedby="{id}-keys"
				onkeydown={onmovekey}
				{title}
			>
				{title}
			</button>
			<span id="{id}-keys" class="sr-only">
				Arrow keys move the chart. With Shift they change its size.
			</span>
		</Card.Title>
		<Card.Description class="truncate" title={description}>{description}</Card.Description>
		<Card.Action>
			<DropdownMenu.Root>
				<DropdownMenu.Trigger
					class={buttonVariants({ variant: 'ghost', size: 'icon-sm' })}
					aria-label="Actions for {title}"
				>
					<EllipsisIcon />
				</DropdownMenu.Trigger>
				<DropdownMenu.Content align="end">
					<DropdownMenu.Group>
						<DropdownMenu.Item onSelect={onedit}>Edit…</DropdownMenu.Item>
						<DropdownMenu.Item
							disabled={!table}
							onSelect={() =>
								goto(`${resolve('/table')}?name=${encodeURIComponent(chart.spec.table)}`)}
						>
							Open table
						</DropdownMenu.Item>
						<DropdownMenu.Item variant="destructive" onSelect={ondelete}>Delete</DropdownMenu.Item>
					</DropdownMenu.Group>
				</DropdownMenu.Content>
			</DropdownMenu.Root>
		</Card.Action>
	</Card.Header>
	<Card.Content
		class={cn('min-h-0 flex-1', selected && 'cursor-pointer')}
		onmousedowncapture={({ button }) => (pressed = button === 0)}
		oncontextmenucapture={() => (pressed = false)}
		onclickcapture={click}
	>
		<ChartView
			{spec}
			{visible}
			focus={focus?.filters}
			ondrill={showRows}
			onpick={onselect}
			{onhover}
		/>
	</Card.Content>
</Card.Root>
