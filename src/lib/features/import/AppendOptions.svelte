<script lang="ts">
	import type { TableMatch } from '#lib/api/index.ts';
	import { Checkbox } from '#lib/components/ui/checkbox/index.ts';
	import * as RadioGroup from '#lib/components/ui/radio-group/index.ts';
	import { Spinner } from '#lib/components/ui/spinner/index.ts';
	import { count, formatNumber } from '#lib/format.ts';
	import type { Output } from './output.svelte.ts';

	let { output, match }: { output: Output; match: TableMatch } = $props();

	const check = $derived(output.appendCheck);
	const skipped = $derived(check ? check.rows - check.newRows : 0);
</script>

<div class="grid gap-5">
	<p class="text-xs text-muted-foreground">
		{#if match.sharedColumns.length === 0}
			<span class="text-warning">
				The table and the file have no columns in common, so every new row will be empty in the
				existing columns.
			</span>
		{:else}
			{count(match.sharedColumns.length, 'column')} will be filled.
		{/if}
		{#if match.newColumns.length > 0}
			New columns: {match.newColumns.join(', ')}.
		{/if}
	</p>

	{#if match.sharedColumns.length > 0}
		<div class="grid gap-2">
			<h3 class="font-medium">Rows to add</h3>
			<RadioGroup.Root
				aria-label="Rows to add"
				bind:value={
					() => (output.onlyNew ? 'new' : 'every'), (value) => (output.onlyNew = value === 'new')
				}
			>
				<label class="flex items-center gap-2">
					<RadioGroup.Item value="every" /> Add every row
				</label>
				<label class="flex items-center gap-2">
					<RadioGroup.Item value="new" /> Add only new rows
				</label>
			</RadioGroup.Root>
		</div>

		{#if output.onlyNew}
			<div class="grid gap-2">
				<h3 class="font-medium">A row is a duplicate when</h3>
				<RadioGroup.Root
					aria-label="A row is a duplicate when"
					bind:value={() => output.compareBy, (value) => output.setCompareBy(value)}
				>
					<label class="flex items-center gap-2">
						<RadioGroup.Item value="all" /> All shared columns are the same
					</label>
					<label class="flex items-center gap-2">
						<RadioGroup.Item value="chosen" /> Only these columns are the same
					</label>
				</RadioGroup.Root>
				{#if output.compareBy === 'chosen'}
					<div class="flex flex-wrap gap-x-5 gap-y-2 pl-6">
						{#each match.sharedColumns as { tableColumn } (tableColumn)}
							<label class="flex items-center gap-2">
								<Checkbox
									bind:checked={
										() => output.compareColumns.includes(tableColumn),
										(checked) =>
											output.setCompareColumns(
												checked
													? [...output.compareColumns, tableColumn]
													: output.compareColumns.filter((name) => name !== tableColumn)
											)
									}
								/>
								{tableColumn}
							</label>
						{/each}
					</div>
				{/if}
			</div>
		{/if}

		<div class="text-xs text-muted-foreground" role="status">
			{#if output.checkingAppend}
				<p class="flex items-center gap-2"><Spinner /> Comparing with {output.table}…</p>
			{:else if output.onlyNew && !output.canCompare}
				<p class="text-warning">Choose at least one column.</p>
			{:else if check && output.onlyNew}
				<p>
					<span class="font-medium text-foreground">
						{formatNumber(check.newRows)} of {count(check.rows, 'row')} will be added.
					</span>
					{#if check.alreadyInTable > 0}
						{formatNumber(check.alreadyInTable)} already in {output.table}.
					{/if}
					{#if check.repeatedInDataset > 0}
						{formatNumber(check.repeatedInDataset)} repeated in the file.
					{/if}
				</p>
				{#if skipped > 0 && match.newColumns.length > 0}
					<p class="mt-1">
						Skipped rows don’t bring their values for {match.newColumns.join(', ')} along. Use “Match
						and add” for that.
					</p>
				{/if}
			{:else if check}
				<p>{count(check.rows, 'row')} will be added.</p>
				{#if skipped > 0}
					<p class="mt-1 text-warning">
						{count(skipped, 'row')}
						{skipped === 1 ? 'is a duplicate' : 'are duplicates'}. Choose “Add only new rows” to
						leave
						{skipped === 1 ? 'it' : 'them'} out.
					</p>
				{/if}
			{/if}
		</div>
	{/if}
</div>
