<script lang="ts">
	import { LineChart, type ChartState } from 'layerchart';
	import type { ChartAxis } from '#lib/api/index.ts';
	import { nearestLine, type PointRef } from './drill.ts';
	import { formatTick } from './labels.ts';
	import { PADDING, spread, VALUE_TICKS, type Plot } from './plot.ts';
	import PlotTooltip from './PlotTooltip.svelte';
	import { underPointer } from './pointer.ts';

	interface Props {
		plot: Plot;
		axis: ChartAxis;
		chart?: ChartState;
	}

	let { plot, axis, chart = $bindable() }: Props = $props();

	const { x, scale, ticks, format } = $derived(spread(plot, axis));

	export function pointAt(event: MouseEvent): PointRef | null {
		const hit = underPointer(chart, event);
		if (!hit) return null;
		const series = nearestLine(hit.row, plot.series.length, hit.value);
		return { point: Number(hit.row.key), series };
	}
</script>

<LineChart
	bind:context={chart}
	data={plot.rows}
	padding={PADDING}
	{x}
	xScale={scale}
	series={plot.series}
	yNice
	points={plot.rows.length === 1}
	props={{
		spline: { strokeWidth: 2, defined: (row: { y: unknown }) => row.y !== null },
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
</LineChart>
