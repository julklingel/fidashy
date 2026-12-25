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
	import ChartView from '#lib/features/chart/ChartView.svelte';
	import { describeSpec, withFilters } from '#lib/features/chart/spec.ts';
	import { describeFilter } from '#lib/features/filter/operators.ts';

	interface Props {
		chart: Chart;
		/** Filters of the dashboard, in addition to those of the chart. */
		filters: Filter[];
		/** Makes the header the handle for dragging. */
		drag: Attachment<HTMLElement>;
		onmovekey: (event: KeyboardEvent) => void;
		onedit: () => void;
		ondelete: () => void;
	}

	let { chart, filters, drag, onmovekey, onedit, ondelete }: Props = $props();

	const id = $props.id();
	const catalog = useCatalog();
	const title = $derived(chart.title || describeSpec(chart.spec));
	const spec = $derived(withFilters(chart.spec, filters));
	const table = $derived(catalog.get(chart.spec.table));
	/** Says which rows the chart shows, like “orders, shop is Rome”. */
	const source = $derived(
		[
			chart.spec.table,
			...chart.spec.filters.map((filter) => describeFilter(filter, table?.columns ?? []))
		].join(', ')
	);

	function showRows(name: string, filters: Filter[]) {
		openRowsWindow({ name, table: chart.spec.table, filters }).catch((error) =>
			toast.error(messageOf(error))
		);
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

<Card.Root size="sm" class="size-full" {@attach watchVisibility}>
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
		<Card.Description class="truncate" title={source}>{source}</Card.Description>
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
	<Card.Content class="min-h-0 flex-1">
		<ChartView {spec} {visible} ondrill={showRows} />
	</Card.Content>
</Card.Root>
