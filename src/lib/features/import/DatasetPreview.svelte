<script lang="ts">
	import type { Dataset } from '#lib/api/index.ts';
	import { columnTypes } from '#lib/features/catalog/column-type.ts';
	import ColumnTypeIcon from '#lib/features/catalog/ColumnTypeIcon.svelte';

	let { dataset, rows = 8 }: { dataset: Dataset; rows?: number } = $props();

	const shown = $derived(dataset.preview.slice(0, rows));
</script>

<div class="overflow-x-auto">
	<table class="text-xs">
		<thead>
			<tr class="border-b">
				{#each dataset.columns as column (column.name)}
					<th
						class={[
							'px-3 py-1.5 font-medium whitespace-nowrap',
							columnTypes[column.type].numeric ? 'text-right' : 'text-left'
						]}
					>
						<span class="inline-flex items-center gap-1.5">
							<ColumnTypeIcon type={column.type} class="size-3" />
							{column.name}
						</span>
					</th>
				{/each}
			</tr>
		</thead>
		<tbody data-selectable>
			<!-- Preview rows have no identity and never change place. -->
			{#each shown as row, index (index)}
				<tr class="border-b last:border-0">
					{#each dataset.columns as column, position (column.name)}
						{const value = $derived(row[position])}
						<td
							class={[
								'max-w-64 truncate px-3 py-1 whitespace-nowrap',
								columnTypes[column.type].numeric && 'text-right tabular-nums'
							]}
						>
							{#if value === null}
								<span class="text-muted-foreground/60">empty</span>
							{:else}
								{value}
							{/if}
						</td>
					{/each}
				</tr>
			{/each}
		</tbody>
	</table>
</div>
