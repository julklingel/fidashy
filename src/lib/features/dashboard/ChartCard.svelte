<script lang="ts">
	import EllipsisIcon from '@lucide/svelte/icons/ellipsis';
	import type { Snippet } from 'svelte';
	import type { Attachment } from 'svelte/attachments';
	import { toast } from 'svelte-sonner';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { messageOf, type Chart, type Filter } from '#lib/api/index.ts';
	import { buttonVariants } from '#lib/components/ui/button/index.ts';
	import * as Card from '#lib/components/ui/card/index.ts';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.ts';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import type { PointRows } from '#lib/features/chart/drill.ts';
	import { describeSpec } from '#lib/features/chart/spec.ts';
	import { cn } from '#lib/utils.ts';
	import { openChartWindow } from './chart-window.ts';
	import { describeChart } from './describe.ts';
	import LinkedChart from './LinkedChart.svelte';

	interface Props {
		dashboardId: string;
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
		/** What the card has inside if it is a chat. */
		chat: Snippet;
	}

	let {
		dashboardId,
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
		onrelease,
		chat
	}: Props = $props();

	const id = $props.id();
	const catalog = useCatalog();
	const title = $derived(chart.title || describeSpec(chart.spec));
	const table = $derived(catalog.get(chart.spec.table));
	const description = $derived(describeChart(chart, table, { focus, selected }));

	function openWindow() {
		openChartWindow(dashboardId, chart).catch((error) => toast.error(messageOf(error)));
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
				<DropdownMenu.Content align="end" class="w-44">
					<DropdownMenu.Group>
						<DropdownMenu.Item onSelect={onedit}>Edit…</DropdownMenu.Item>
						<!-- Only the main window knows the AI and what was said before. -->
						{#if chart.spec.kind !== 'chat'}
							<DropdownMenu.Item onSelect={openWindow}>Open in own window</DropdownMenu.Item>
						{/if}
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
	<Card.Content class="min-h-0 flex-1">
		{#if chart.spec.kind === 'chat'}
			{@render chat()}
		{:else}
			<LinkedChart
				{chart}
				{filters}
				{focus}
				{selected}
				{visible}
				{onhover}
				{onleave}
				{onselect}
				{onrelease}
			/>
		{/if}
	</Card.Content>
</Card.Root>
