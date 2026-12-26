<script lang="ts">
	import { AreaChart, type ChartState } from 'layerchart';
	import type { ChartAxis } from '#lib/api/index.ts';
	import { nearestLine, stackedPart, type PointRef } from './drill.ts';
	import { formatTick } from './labels.ts';
	import { PADDING, spread, VALUE_TICKS, type Plot } from './plot.ts';
	import PlotTooltip from './PlotTooltip.svelte';
	import { underPointer } from './pointer.ts';

	interface Props {
		plot: Plot;
		axis: ChartAxis;
		/** Puts the categories on top of each other. Otherwise they all start at zero. */
		stacked: boolean;
		chart?: ChartState;
	}

	let { plot, axis, stacked, chart = $bindable() }: Props = $props();

	const { x, scale, ticks, format } = $derived(spread(plot, axis));

	export function pointAt(event: MouseEvent): PointRef | null {
		const hit = underPointer(chart, event);
		if (!hit) return null;
		const find = stacked ? stackedPart : nearestLine;
		return { point: Number(hit.row.key), series: find(hit.row, plot.series.length, hit.value) };
	}
</script>

<AreaChart
	bind:context={chart}
	data={plot.rows}
	padding={PADDING}
	{x}
	xScale={scale}
	series={plot.series}
	seriesLayout={stacked ? 'stackDiverging' : 'overlap'}
	props={{
		area: {
			// Areas that cover each other have to shine through.
			fillOpacity: stacked || plot.series.length === 1 ? 0.35 : 0.12,
			line: { strokeWidth: 2 }
		},
		highlight: { points: { r: 4 } },
		tooltip: { context: { mode: 'bisect-x' } },
		xAxis: { ticks, format, tickOcclusion: true },
		grid: { yTicks: VALUE_TICKS },
		yAxis: { format: formatTick, ticks: VALUE_TICKS }
	}}
>
	{#snippet tooltip()}
		<PlotTooltip />
	{/snippet}
</AreaChart>
