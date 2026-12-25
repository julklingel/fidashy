<script lang="ts">
	import type { TableColumn } from '#lib/api/index.ts';
	import ColumnTypeIcon from '#lib/features/catalog/ColumnTypeIcon.svelte';

	interface Props {
		columns: TableColumn[];
		onpick: (name: string) => void;
	}

	/** The columns that a formula can read. A click inserts one. */
	let { columns, onpick }: Props = $props();

	const id = $props.id();
</script>

<section class="grid min-w-0 content-start gap-2" aria-labelledby={id}>
	<h3 {id} class="flex h-7 items-center text-xs font-medium">Columns</h3>
	<div class="h-56 overflow-y-auto rounded-md border p-1">
		{#each columns as { name, type } (name)}
			<button
				type="button"
				class="flex w-full items-center gap-2 rounded-md px-2 py-1 text-left text-xs outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:ring-inset"
				title="Insert [{name}]"
				onclick={() => onpick(name)}
			>
				<ColumnTypeIcon {type} />
				<span class="truncate">{name}</span>
			</button>
		{/each}
	</div>
</section>
