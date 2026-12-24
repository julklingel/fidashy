<script lang="ts">
	import ArrowLeftRightIcon from '@lucide/svelte/icons/arrow-left-right';
	import Working from '#lib/components/Working.svelte';
	import { Checkbox } from '#lib/components/ui/checkbox/index.ts';
	import * as RadioGroup from '#lib/components/ui/radio-group/index.ts';
	import type { Column } from '#lib/api/index.ts';
	import { count, formatNumber, formatPercent } from '#lib/format.ts';
	import ColumnSelect from '#lib/features/catalog/ColumnSelect.svelte';
	import type { Output } from './output.svelte.ts';

	let { output, tableColumns }: { output: Output; tableColumns: Column[] } = $props();

	const check = $derived(output.check);
	const shared = $derived(
		(output.match?.sharedColumns ?? []).filter(
			(column) =>
				column.datasetColumn !== output.datasetKey && column.tableColumn !== output.tableKey
		)
	);
</script>

<div class="grid gap-5">
	<div class="grid gap-2">
		<h3 class="font-medium">Matching columns</h3>
		<div class="grid grid-cols-[1fr_auto_1fr] items-center gap-2">
			<ColumnSelect
				columns={tableColumns}
				value={output.tableKey}
				label="Column in {output.table}"
				onchange={(name) => output.setKeys(name, output.datasetKey)}
			/>
			<ArrowLeftRightIcon class="size-3.5 text-muted-foreground" />
			<ColumnSelect
				columns={output.dataset.columns}
				value={output.datasetKey}
				label="Column in {output.dataset.name}"
				onchange={(name) => output.setKeys(output.tableKey, name)}
			/>
		</div>
		{#if !output.tableKey || !output.datasetKey}
			<p class="text-xs text-warning">Choose the columns that belong together.</p>
		{:else if output.checking}
			<Working>Counting the rows that match…</Working>
		{:else if check}
			<p
				class={['text-xs', check.matchedLeftRows === 0 ? 'text-warning' : 'text-muted-foreground']}
			>
				{formatNumber(check.matchedLeftRows)} of {count(check.leftRows, 'row')} in {output.table}
				find a match ({formatPercent(check.matchedLeftRows, check.leftRows)}).
			</p>
			{#if check.repeatedRightKeys > 0}
				<p class="text-xs text-warning">
					{count(check.repeatedRightKeys, 'value')}
					{check.repeatedRightKeys === 1 ? 'appears' : 'appear'} more than once in the file. Matching
					rows get the data of the first one.
				</p>
			{/if}
		{/if}
	</div>

	{#if output.addableColumns.length > 0}
		<div class="grid gap-2">
			<h3 class="font-medium">New columns to add</h3>
			<div class="flex flex-wrap gap-x-5 gap-y-2">
				{#each output.addableColumns as column (column)}
					<label class="flex items-center gap-2">
						<Checkbox
							bind:checked={
								() => output.newColumns.includes(column),
								(checked) => {
									output.newColumns = checked
										? [...output.newColumns, column]
										: output.newColumns.filter((name) => name !== column);
								}
							}
						/>
						{column}
					</label>
				{/each}
			</div>
		</div>
	{/if}

	{#if shared.length > 0}
		<div class="grid gap-2">
			<h3 class="font-medium">Columns that already exist</h3>
			<p class="text-xs text-muted-foreground">
				{shared.map((column) => column.tableColumn).join(', ')}
			</p>
			<RadioGroup.Root bind:value={output.sharedValues}>
				<label class="flex items-center gap-2">
					<RadioGroup.Item value="keep" /> Leave them as they are
				</label>
				<label class="flex items-center gap-2">
					<RadioGroup.Item value="fillEmpty" /> Fill in only what is empty
				</label>
				<label class="flex items-center gap-2">
					<RadioGroup.Item value="overwrite" /> Replace them with the values from the file
				</label>
			</RadioGroup.Root>
		</div>
	{/if}

	{#if check && check.unmatchedRightRows > 0}
		<label class="flex items-center gap-2">
			<Checkbox bind:checked={output.addUnmatched} />
			Also add the {count(check.unmatchedRightRows, 'row')} from the file without a match
		</label>
	{/if}
</div>
