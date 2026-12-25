<script lang="ts">
	import * as Chart from '#lib/components/ui/chart/index.ts';
	import { formatValue } from './labels.ts';

	interface Props {
		/** Full name of the point under the pointer, by its x value. Missing if there is no x axis. */
		label?: (x: unknown) => string;
		/** Names by key, if the chart does not know them. */
		names?: Map<string, string>;
	}

	let { label, names }: Props = $props();
</script>

<Chart.Tooltip hideLabel={!label} labelFormatter={(x) => label?.(x) ?? ''}>
	{#snippet formatter({ value, name, item })}
		{#if typeof value === 'number'}
			<span
				class="size-2.5 shrink-0 rounded-[2px] bg-(--swatch)"
				style:--swatch={item.color}
				aria-hidden="true"
			></span>
			<span class="max-w-48 truncate text-muted-foreground">{names?.get(item.key) ?? name}</span>
			<span class="ml-auto font-mono font-medium tabular-nums">{formatValue(value)}</span>
		{/if}
	{/snippet}
</Chart.Tooltip>
