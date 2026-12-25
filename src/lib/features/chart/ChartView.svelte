<script lang="ts">
	import type { ChartSpec, Filter } from '#lib/api/index.ts';
	import { Skeleton } from '#lib/components/ui/skeleton/index.ts';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import { cn } from '#lib/utils.ts';
	import { ChartFeed, useChartCache } from './chart-feed.svelte.ts';
	import BigNumber from './BigNumber.svelte';
	import ChartPlot from './ChartPlot.svelte';
	import type { PointRows } from './drill.ts';
	import { omissions } from './labels.ts';
	import { withFilters } from './spec.ts';
	import SummaryTable from './SummaryTable.svelte';

	interface Props {
		spec: ChartSpec;
		/** Charts that nobody sees do not have to read their data. */
		visible?: boolean;
		/** Shows only these rows, until they are no longer in focus. */
		focus?: Filter[] | null;
		/** Offers to show the rows with these filters, which include those of the chart. */
		ondrill?: (rows: PointRows) => void;
		/** A click on a point. */
		onpick?: (rows: PointRows) => void;
		/** The pointer is on another point, or on none. */
		onhover?: (rows: PointRows | null) => void;
	}

	/** A chart that follows its table. */
	let { spec, visible = true, focus = null, ondrill, onpick, onhover }: Props = $props();

	const catalog = useCatalog();
	const cache = useChartCache();
	const whole = new ChartFeed(cache);
	/** Separate, so that the whole chart is there again as soon as the focus is gone. */
	const focused = new ChartFeed(cache);
	const feed = $derived(focus && (focused.data || focused.error) ? focused : whole);

	$effect(() => {
		// The list of tables is new after every change in the database.
		if (visible && catalog.loaded) void whole.show(spec, catalog.tables);
	});

	$effect(() => {
		if (!focus) focused.clear();
		else if (visible && catalog.loaded) {
			void focused.show(withFilters(spec, focus), catalog.tables);
		}
	});

	const note = $derived(feed.data && feed.spec ? omissions(feed.spec, feed.data) : null);
</script>

<!-- Fades only if the rows in focus take a while. -->
<div
	class={cn(
		'flex size-full min-h-0 flex-col gap-1 transition-opacity',
		focused.loading && 'opacity-50 delay-200'
	)}
	aria-busy={whole.loading || focused.loading}
>
	{#if feed.error}
		<p class="m-auto max-w-xs text-center text-muted-foreground" role="alert">{feed.error}</p>
	{:else if !feed.data || !feed.spec}
		<Skeleton class="size-full" />
	{:else if feed.spec.kind === 'table'}
		{const table = $derived(catalog.get(feed.spec.table))}
		{#if table}
			{#key table.name}
				<SummaryTable {table} spec={feed.spec} data={feed.data} />
			{/key}
		{/if}
	{:else if feed.spec.kind === 'card'}
		<BigNumber value={feed.data.points[0]?.values[0] ?? null} />
	{:else if feed.data.points.length === 0}
		<p class="m-auto text-center text-muted-foreground">
			{feed.spec.filters.length > 0 ? 'No row fits the filters.' : 'There is nothing to show yet.'}
		</p>
	{:else}
		<ChartPlot
			spec={feed.spec}
			data={feed.data}
			base={whole.data ?? undefined}
			{ondrill}
			{onpick}
			{onhover}
		/>
	{/if}
	{#if note}
		<p class="shrink-0 truncate text-center text-xs text-muted-foreground" title={note}>{note}</p>
	{/if}
</div>
