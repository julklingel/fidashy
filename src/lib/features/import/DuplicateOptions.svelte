<script lang="ts">
	import { Checkbox } from '#lib/components/ui/checkbox/index.ts';
	import * as RadioGroup from '#lib/components/ui/radio-group/index.ts';
	import Working from '#lib/components/Working.svelte';
	import { count, formatNumber } from '#lib/format.ts';
	import type { Duplicates } from './duplicates.svelte.ts';

	interface Props {
		duplicates: Duplicates;
		/** The table that the rows are added to. Without one they become a new table. */
		table?: string;
		/** Columns that only the file has. */
		newColumns?: string[];
	}

	let { duplicates, table, newColumns = [] }: Props = $props();

	const text = $derived(
		table === undefined
			? {
					title: 'Rows to save',
					every: 'Keep every row',
					skip: 'Leave out duplicates',
					all: 'All columns are the same',
					action: 'saved'
				}
			: {
					title: 'Rows to add',
					every: 'Add every row',
					skip: 'Add only new rows',
					all: 'All shared columns are the same',
					action: 'added'
				}
	);
	const result = $derived(duplicates.result);
	const skipped = $derived(result ? result.rows - result.newRows : 0);
</script>

<div class="grid gap-5">
	<div class="grid gap-2">
		<h3 class="font-medium">{text.title}</h3>
		<RadioGroup.Root
			aria-label={text.title}
			bind:value={
				() => (duplicates.skip ? 'skip' : 'every'), (value) => (duplicates.skip = value === 'skip')
			}
		>
			<label class="flex items-center gap-2">
				<RadioGroup.Item value="every" />
				{text.every}
			</label>
			<label class="flex items-center gap-2">
				<RadioGroup.Item value="skip" />
				{text.skip}
			</label>
		</RadioGroup.Root>
	</div>

	{#if duplicates.skip}
		<div class="grid gap-2">
			<h3 class="font-medium">A row is a duplicate when</h3>
			<RadioGroup.Root
				aria-label="A row is a duplicate when"
				bind:value={() => duplicates.compareBy, (value) => duplicates.setCompareBy(value)}
			>
				<label class="flex items-center gap-2">
					<RadioGroup.Item value="all" />
					{text.all}
				</label>
				<label class="flex items-center gap-2">
					<RadioGroup.Item value="chosen" /> Only these columns are the same
				</label>
			</RadioGroup.Root>
			{#if duplicates.compareBy === 'chosen'}
				<div class="flex flex-wrap gap-x-5 gap-y-2 pl-6">
					{#each duplicates.columns as column (column)}
						<label class="flex items-center gap-2">
							<Checkbox
								bind:checked={
									() => duplicates.chosen.includes(column),
									(checked) =>
										duplicates.setChosen(
											checked
												? [...duplicates.chosen, column]
												: duplicates.chosen.filter((name) => name !== column)
										)
								}
							/>
							{column}
						</label>
					{/each}
				</div>
			{/if}
		</div>
	{/if}

	{#if duplicates.checking}
		<Working>
			{table === undefined ? 'Looking for duplicate rows…' : `Comparing the rows with “${table}”…`}
		</Working>
	{:else}
		<div class="grid gap-1 text-xs text-muted-foreground" role="status">
			{#if duplicates.error}
				<p class="text-destructive">{duplicates.error}</p>
			{:else if duplicates.skip && !duplicates.possible}
				<p class="text-warning">Choose at least one column.</p>
			{:else if result && duplicates.skip}
				<p>
					<span class="font-medium text-foreground">
						{formatNumber(result.newRows)} of {count(result.rows, 'row')} will be {text.action}.
					</span>
					{#if result.alreadyInTable > 0}
						{formatNumber(result.alreadyInTable)} already in {table}.
					{/if}
					{#if result.repeatedInDataset > 0}
						{formatNumber(result.repeatedInDataset)} repeated in the file.
					{/if}
				</p>
				{#if skipped > 0 && newColumns.length > 0}
					<p>
						Skipped rows don’t bring their values for {newColumns.join(', ')} along. Use “Match and add”
						for that.
					</p>
				{/if}
			{:else if result && skipped > 0}
				<p class="text-warning">
					{count(skipped, 'row')}
					{skipped === 1 ? 'is a duplicate' : 'are duplicates'}. Choose “{text.skip}” to leave
					{skipped === 1 ? 'it' : 'them'} out.
				</p>
			{:else if result}
				<p>No duplicates found. {count(result.rows, 'row')} will be {text.action}.</p>
			{/if}
		</div>
	{/if}
</div>
