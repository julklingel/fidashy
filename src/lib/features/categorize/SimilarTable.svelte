<script lang="ts">
	import type { SvelteSet } from 'svelte/reactivity';
	import type { Column, SimilarGroup, SimilarRow } from '#lib/api/index.ts';
	import { Checkbox } from '#lib/components/ui/checkbox/index.ts';
	import { columnTypes } from '#lib/features/catalog/column-type.ts';
	import { count, formatNumber } from '#lib/format.ts';

	interface Props {
		columns: Column[];
		groups: SimilarGroup[];
		/** Rows that keep their category. */
		unticked: SvelteSet<number>;
	}

	/** Similar rows to choose from, with the columns that the user wants to see. */
	let { columns, groups, unticked }: Props = $props();

	const all = $derived(groups.flatMap((group) => group.rows));
	const hasCurrent = $derived(all.some(({ current }) => current !== null));

	function tick(rows: SimilarRow[], ticked: boolean) {
		for (const { row } of rows) {
			if (ticked) unticked.delete(row);
			else unticked.add(row);
		}
	}
</script>

{#snippet several(rows: SimilarRow[], label: string)}
	{const left = $derived(rows.filter(({ row }) => unticked.has(row)).length)}
	<Checkbox
		aria-label={label}
		bind:checked={() => left === 0, (ticked) => tick(rows, ticked)}
		indeterminate={left > 0 && left < rows.length}
	/>
{/snippet}

<div class="max-h-[50svh] overflow-auto rounded-md border" data-selectable>
	<table class="w-full text-left text-xs">
		<thead class="sticky top-0 z-10 bg-sidebar shadow-[0_1px_0_var(--border)]">
			<tr>
				<th class="w-8 py-2 pl-3">{@render several(all, 'All rows')}</th>
				{#each columns as { name, type } (name)}
					<th
						class={[
							'px-2 py-2 font-medium whitespace-nowrap',
							columnTypes[type].numeric && 'text-right'
						]}
					>
						{name}
					</th>
				{/each}
				{#if hasCurrent}<th class="px-2 py-2 font-medium whitespace-nowrap">Category now</th>{/if}
			</tr>
		</thead>
		{#each groups as group (group.pattern)}
			<tbody class="border-t first-of-type:border-t-0">
				{#if groups.length > 1}
					<tr class="bg-muted/60">
						<td class="py-1.5 pl-3">
							{@render several(group.rows, `All rows like ${group.pattern}`)}
						</td>
						<td class="px-2 py-1.5 font-medium" colspan={columns.length + 1}>
							<span class="line-clamp-1">{group.pattern}</span>
						</td>
					</tr>
				{/if}
				{#each group.rows as { row, values, current } (row)}
					<tr class={['border-t', unticked.has(row) && 'text-muted-foreground']}>
						<td class="py-1.5 pl-3">
							<Checkbox
								aria-label={values.join(', ')}
								bind:checked={
									() => !unticked.has(row), (ticked) => tick([{ row, values, current }], ticked)
								}
							/>
						</td>
						{#each columns as { name, type }, index (name)}
							<td
								class={[
									'max-w-64 truncate px-2 py-1.5',
									columnTypes[type].numeric && 'text-right tabular-nums'
								]}
								title={values[index]}
							>
								{values[index]}
							</td>
						{/each}
						{#if hasCurrent}<td class="max-w-48 truncate px-2 py-1.5">{current}</td>{/if}
					</tr>
				{/each}
				{#if group.rowCount > group.rows.length}
					<tr class="border-t text-muted-foreground">
						<td></td>
						<td class="px-2 py-1.5" colspan={columns.length + 1}>
							and {formatNumber(group.rowCount - group.rows.length)} more of the same kind, out of
							{count(group.rowCount, 'row')}
						</td>
					</tr>
				{/if}
			</tbody>
		{/each}
	</table>
</div>
