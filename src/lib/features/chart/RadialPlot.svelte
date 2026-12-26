<script lang="ts">
	import { ArcChart, type ChartState } from 'layerchart';
	import type { PointRef } from './drill.ts';
	import type { Plot } from './plot.ts';
	import PlotTooltip from './PlotTooltip.svelte';
	import { underPointer } from './pointer.ts';

	/** The largest value leaves a quarter open, so that its end is easy to see. */
	const RANGE = 270;
	/** With values below zero, rings go both ways from the top and leave a gap at the bottom. */
	const HALF_RANGE = 160;
	/** The part of the radius that stays empty in the middle, and between two rings. */
	const HOLE = 0.25;
	const GAP = 0.2;
	/** A few rings are not thicker than this many would be, so that they still look like rings. */
	const MIN_RINGS = 4;

	let { plot, chart = $bindable() }: { plot: Plot; chart?: ChartState } = $props();

	/** Rings share the radius evenly, from the outside to the inside. */
	const rings = $derived.by(() => {
		const step = (1 - HOLE) / Math.max(plot.rows.length, MIN_RINGS);
		return plot.rows.map((row, index) => {
			const outerRadius = 1 - index * step;
			const innerRadius = (outerRadius - step * (1 - GAP)) / outerRadius;
			return {
				key: row.key,
				label: row.label,
				color: row.color,
				data: [row],
				props: { outerRadius, innerRadius }
			};
		});
	});
	// Rings without any length still need a scale.
	const longest = $derived(Math.max(...plot.rows.map(({ size }) => size)) || 1);
	const bothWays = $derived(plot.rows.some(({ s0 }) => (s0 ?? 0) < 0));
	const range = $derived(bothWays ? HALF_RANGE : RANGE);
	const radians = (degrees: number) => (degrees * Math.PI) / 180;

	export function pointAt(event: MouseEvent): PointRef | null {
		const hit = underPointer(chart, event);
		return hit && { point: Number(hit.row.key), series: null };
	}
</script>

<ArcChart
	bind:context={chart}
	key="key"
	label="label"
	value="s0"
	range={[0, range]}
	trackStartAngle={bothWays ? radians(-range) : undefined}
	trackEndAngle={radians(range)}
	maxValue={longest}
	cornerRadius={3}
	series={rings}
	props={{ arc: { track: { fill: 'var(--muted)' } } }}
>
	{#snippet tooltip()}
		<PlotTooltip round />
	{/snippet}
</ArcChart>
