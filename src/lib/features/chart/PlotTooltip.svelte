<script lang="ts">
	import { getChartContext } from 'layerchart';
	import * as Chart from '#lib/components/ui/chart/index.ts';
	import { formatValue } from './labels.ts';
	import type { PlotRow } from './plot.ts';

	/** `round` is for slices and rings, which have no axis. Their names stand next to the values. */
	let { round = false }: { round?: boolean } = $props();

	const chart = getChartContext();
	const row = $derived(chart.tooltip.data as PlotRow | null);
	/** Full name of the point under the pointer. */
	const label = $derived(row?.label ?? '');
</script>

<Chart.Tooltip hideLabel={round} labelFormatter={() => label}>
	{#snippet formatter({ value, name, item })}
		{#if typeof value === 'number'}
			<span
				class="size-2.5 shrink-0 rounded-[2px] bg-(--swatch)"
				style:--swatch={item.color}
				aria-hidden="true"
			></span>
			<span class="max-w-48 truncate text-muted-foreground">{round ? label : name}</span>
			<span class="ml-auto font-mono font-medium tabular-nums">
				{formatValue(round ? (row?.s0 ?? 0) : value)}
			</span>
		{/if}
	{/snippet}
</Chart.Tooltip>
