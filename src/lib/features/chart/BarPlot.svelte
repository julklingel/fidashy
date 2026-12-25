<script lang="ts">
	import { scaleBand, type ScaleBand } from 'd3-scale';
	import { BarChart, type ChartState } from 'layerchart';
	import { stackedPart, type PointRef } from './drill.ts';
	import { formatTick } from './labels.ts';
	import { PADDING, VALUE_TICKS, type Plot } from './plot.ts';
	import PlotTooltip from './PlotTooltip.svelte';
	import { underPointer } from './pointer.ts';

	interface Props {
		plot: Plot;
		/** Puts the categories on top of each other instead of side by side. */
		stacked: boolean;
		chart?: ChartState;
	}

	let { plot, stacked, chart = $bindable() }: Props = $props();

	const rows = $derived(new Map(plot.rows.map((row) => [row.key, row])));

	export function pointAt(event: MouseEvent): PointRef | null {
		const hit = underPointer(chart, event);
		if (!chart || !hit) return null;
		const point = Number(hit.row.key);
		const count = plot.series.length;
		if (stacked) return { point, series: stackedPart(hit.row, count, hit.value) };
		// Bars that stand side by side share the width of the point evenly.
		const bars = chart.xScale as ScaleBand<string>;
		const start = bars(hit.row.key) ?? 0;
		const series = Math.floor(((hit.x - start) / bars.bandwidth()) * count);
		return { point, series: series >= 0 && series < count ? series : null };
	}
</script>

<BarChart
	bind:context={chart}
	data={plot.rows}
	padding={PADDING}
	x="key"
	xScale={scaleBand().padding(plot.rows.length > 60 ? 0.1 : 0.25)}
	series={plot.series}
	seriesLayout={stacked ? 'stackDiverging' : 'group'}
	props={{
		// The gaps between the parts of a bar have the color of the card.
		bars: { stroke: 'var(--card)', strokeWidth: plot.rows.length > 60 ? 0 : 1, radius: 3 },
		// It lies on top of the bars, so they have to shine through.
		highlight: { area: { class: 'fill-foreground/8' } },
		xAxis: { format: (key: string) => rows.get(key)?.tick ?? '', tickOcclusion: true },
		grid: { yTicks: VALUE_TICKS },
		yAxis: { format: formatTick, ticks: VALUE_TICKS }
	}}
>
	{#snippet tooltip()}
		<PlotTooltip label={(key) => rows.get(String(key))?.label ?? ''} />
	{/snippet}
</BarChart>
