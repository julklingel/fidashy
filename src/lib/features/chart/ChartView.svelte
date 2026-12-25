<script lang="ts">
	import type { ChartSpec, Filter } from '#lib/api/index.ts';
	import { Skeleton } from '#lib/components/ui/skeleton/index.ts';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import { ChartFeed, useChartCache } from './chart-feed.svelte.ts';
	import ChartPlot from './ChartPlot.svelte';
	import { omissions } from './labels.ts';

	interface Props {
		spec: ChartSpec;
		/** Charts that nobody sees do not have to read their data. */
		visible?: boolean;
		/** Offers to show the rows behind a point, which these filters find. */
		ondrill?: (name: string, filters: Filter[]) => void;
	}

	/** A chart that follows its table. */
	let { spec, visible = true, ondrill }: Props = $props();

	const catalog = useCatalog();
	const feed = new ChartFeed(useChartCache());

	$effect(() => {
		// The list of tables is new after every change in the database.
		if (visible && catalog.loaded) void feed.show(spec, catalog.tables);
	});

	const note = $derived(feed.data && feed.spec ? omissions(feed.spec, feed.data) : null);
</script>

<div class="flex size-full min-h-0 flex-col gap-1" aria-busy={feed.loading}>
	{#if feed.error}
		<p class="m-auto max-w-xs text-center text-muted-foreground" role="alert">{feed.error}</p>
	{:else if !feed.data || !feed.spec}
		<Skeleton class="size-full" />
	{:else if feed.data.points.length === 0}
		<p class="m-auto text-center text-muted-foreground">
			{feed.spec.filters.length > 0 ? 'No row fits the filters.' : 'There is nothing to show yet.'}
		</p>
	{:else}
		<ChartPlot spec={feed.spec} data={feed.data} {ondrill} />
	{/if}
	{#if note}
		<p class="shrink-0 truncate text-center text-xs text-muted-foreground" title={note}>{note}</p>
	{/if}
</div>
