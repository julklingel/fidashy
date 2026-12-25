<script lang="ts">
	import type { FormulaCheck } from '#lib/api/index.ts';
	import { columnTypes } from '#lib/features/catalog/column-type.ts';

	interface Props {
		check: FormulaCheck | null;
		/** The header of the results. */
		name: string;
		/** Whether the results belong to an earlier formula. */
		outdated: boolean;
	}

	/** What the formula gives for the first rows. */
	let { check, name, outdated }: Props = $props();

	const isNumeric = $derived(check !== null && columnTypes[check.type].numeric);
</script>

<section class="flex min-w-0 flex-col gap-2" aria-label="Results">
	<h3 class="flex h-7 items-center text-xs font-medium">First rows</h3>
	<div class="h-56 overflow-auto rounded-md border">
		{#if check}
			<table class={['w-full text-xs transition-opacity', outdated && 'opacity-50']}>
				<thead class="sticky top-0 bg-popover">
					<tr class="border-b text-left">
						{#each check.columns as column (column)}
							<th class="max-w-40 truncate px-2 py-1 font-normal text-muted-foreground">
								{column}
							</th>
						{/each}
						<th class={['max-w-40 truncate px-2 py-1 font-medium', isNumeric && 'text-right']}>
							{name}
						</th>
					</tr>
				</thead>
				<tbody>
					{#each check.rows as row, index (index)}
						<tr class="border-b last:border-0">
							{#each row as value, position (position)}
								{const isResult = $derived(position === row.length - 1)}
								<td
									class={[
										'max-w-40 truncate px-2 py-1',
										isResult ? 'font-medium' : 'text-muted-foreground',
										isResult && isNumeric && 'text-right tabular-nums'
									]}
									title={value}
								>
									{#if value === null}
										<span class="font-normal text-muted-foreground/50">empty</span>
									{:else}{value}{/if}
								</td>
							{/each}
						</tr>
					{:else}
						<tr><td class="px-2 py-1 text-muted-foreground">This table has no rows.</td></tr>
					{/each}
				</tbody>
			</table>
		{:else}
			<p class="p-2 text-xs text-muted-foreground">
				The results appear here as soon as the formula works.
			</p>
		{/if}
	</div>
</section>
