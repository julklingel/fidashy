<script lang="ts">
	import type { Column, DuplicateSet } from '#lib/api/index.ts';
	import { columnTypes } from '#lib/features/catalog/column-type.ts';
	import { formatNumber } from '#lib/format.ts';

	interface Props {
		columns: Column[];
		sets: DuplicateSet[];
	}

	/** Sets of rows that are the same. Values that get lost, because the row that stays has others, stand out. */
	let { columns, sets }: Props = $props();
</script>

<div class="max-h-[36svh] overflow-auto rounded-md border" data-selectable>
	<table class="w-full text-left text-xs">
		<thead class="sticky top-0 z-10 bg-sidebar shadow-[0_1px_0_var(--border)]">
			<tr>
				<th class="px-3 py-2"><span class="sr-only">What happens</span></th>
				{#each columns as column (column.name)}
					<th
						class={[
							'px-2 py-2 font-medium whitespace-nowrap',
							columnTypes[column.type].numeric && 'text-right'
						]}
					>
						{column.name}
					</th>
				{/each}
			</tr>
		</thead>
		<!-- Examples have no identity and never change place. -->
		{#each sets as { rows, removed }, index (index)}
			{const [kept, ...others] = $derived(rows)}
			<tbody class="border-t-4 border-muted first-of-type:border-t-0">
				{#each rows as row, place (place)}
					<tr class={['border-t first:border-t-0', place > 0 && 'text-muted-foreground']}>
						<td class={['px-3 py-1.5 whitespace-nowrap', place === 0 && 'font-medium']}>
							{place === 0 ? 'Stays' : 'Removed'}
						</td>
						{#each columns as column, position (column.name)}
							{const value = $derived(row[position])}
							<td
								class={[
									'max-w-56 truncate px-2 py-1.5 whitespace-nowrap',
									columnTypes[column.type].numeric && 'text-right tabular-nums',
									value !== kept?.[position] && 'font-medium text-warning'
								]}
								title={value}
							>
								{#if value === null}
									<span class="opacity-60">empty</span>
								{:else}
									{value}
								{/if}
							</td>
						{/each}
					</tr>
				{/each}
				{#if removed > others.length}
					<tr class="border-t text-muted-foreground">
						<td class="px-3 py-1.5" colspan={columns.length + 1}>
							and {formatNumber(removed - others.length)} more that
							{removed - others.length === 1 ? 'is' : 'are'} removed
						</td>
					</tr>
				{/if}
			</tbody>
		{/each}
	</table>
</div>
