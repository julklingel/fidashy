<script lang="ts">
	import { scaleBand } from 'd3-scale';
	import { BarChart } from 'layerchart';
	import { formatTick } from './labels.ts';
	import { PADDING, VALUE_TICKS, type Plot } from './plot.ts';
	import PlotTooltip from './PlotTooltip.svelte';

	interface Props {
		plot: Plot;
		/** Puts the categories on top of each other instead of side by side. */
		stacked: boolean;
	}

	let { plot, stacked }: Props = $props();

	const rows = $derived(new Map(plot.rows.map((row) => [row.key, row])));
</script>

<BarChart
	data={plot.rows}
	padding={PADDING}
	x="key"
	xScale={scaleBand().padding(plot.rows.length > 60 ? 0.1 : 0.25)}
	series={plot.series}
	seriesLayout={stacked ? 'stackDiverging' : 'group'}
	props={{
		// The gaps between the parts of a bar have the color of the card.
		bars: { stroke: 'var(--card)', strokeWidth: plot.rows.length > 60 ? 0 : 1, radius: 3 },
		highlight: { area: { class: 'fill-muted' } },
		xAxis: { format: (key: string) => rows.get(key)?.tick ?? '', tickOcclusion: true },
		grid: { yTicks: VALUE_TICKS },
		yAxis: { format: formatTick, ticks: VALUE_TICKS }
	}}
>
	{#snippet tooltip()}
		<PlotTooltip label={(key) => rows.get(String(key))?.label ?? ''} />
	{/snippet}
</BarChart>
