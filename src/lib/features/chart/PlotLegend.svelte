<script lang="ts">
	interface Props {
		items: { key: string; label: string; color: string }[];
	}

	let { items }: Props = $props();
</script>

<ul class="flex shrink-0 flex-wrap justify-center gap-x-3 gap-y-1 text-xs">
	{#each items as { key, label, color } (key)}
		<li class="flex min-w-0 items-center gap-1.5">
			<span
				class="size-2.5 shrink-0 rounded-[2px] bg-(--swatch)"
				style:--swatch={color}
				aria-hidden="true"
			></span>
			<span class="max-w-32 truncate" title={label}>{label}</span>
		</li>
	{/each}
</ul>
