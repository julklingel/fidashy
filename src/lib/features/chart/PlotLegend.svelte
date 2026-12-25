<script lang="ts">
	interface Props {
		items: { key: string; label: string; color: string; detail?: string }[];
	}

	let { items }: Props = $props();
</script>

<ul class="flex shrink-0 flex-wrap justify-center gap-x-3 gap-y-1 text-xs">
	{#each items as { key, label, color, detail } (key)}
		<li class="flex min-w-0 items-center gap-1.5">
			<span
				class="size-2.5 shrink-0 rounded-[2px] bg-(--swatch)"
				style:--swatch={color}
				aria-hidden="true"
			></span>
			<span class="max-w-32 truncate" title={label}>{label}</span>
			{#if detail}<span class="text-muted-foreground tabular-nums">{detail}</span>{/if}
		</li>
	{/each}
</ul>
