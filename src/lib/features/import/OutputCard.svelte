<script lang="ts">
	import CheckIcon from '@lucide/svelte/icons/check';
	import CopyPlusIcon from '@lucide/svelte/icons/copy-plus';
	import ListPlusIcon from '@lucide/svelte/icons/list-plus';
	import MergeIcon from '@lucide/svelte/icons/merge';
	import * as Field from '#lib/components/ui/field/index.ts';
	import { Input } from '#lib/components/ui/input/index.ts';
	import * as RadioGroup from '#lib/components/ui/radio-group/index.ts';
	import * as Select from '#lib/components/ui/select/index.ts';
	import { Spinner } from '#lib/components/ui/spinner/index.ts';
	import Working from '#lib/components/Working.svelte';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import { columnTypes } from '#lib/features/catalog/column-type.ts';
	import { count, formatNumber } from '#lib/format.ts';
	import DuplicateOptions from './DuplicateOptions.svelte';
	import DatasetPreview from './DatasetPreview.svelte';
	import EnrichOptions from './EnrichOptions.svelte';
	import OptionCard from './OptionCard.svelte';
	import type { Output } from './output.svelte.ts';

	let { output }: { output: Output } = $props();

	const id = $props.id();
	const catalog = useCatalog();
	const hasTables = $derived(catalog.tables.length > 0);
	const suggestion = $derived(output.suggested);
	const savedDetail = $derived(
		output.outcome?.rowsSkipped
			? `, ${count(output.outcome.rowsAdded, 'row')} added, ${formatNumber(output.outcome.rowsSkipped)} skipped`
			: ''
	);
</script>

<article class="overflow-hidden rounded-lg border bg-card">
	<header class="flex items-center gap-3 border-b px-3 py-2.5">
		<div class="min-w-0 flex-1">
			<h2 class="truncate font-medium">{output.dataset.name}</h2>
			<p class="text-xs text-muted-foreground tabular-nums">
				{count(output.dataset.rowCount, 'row')}, {count(output.dataset.columns.length, 'column')}
			</p>
		</div>
		{#if output.saving}
			<Spinner class="text-muted-foreground" />
		{:else if output.saved}
			<span class="flex items-center gap-1 text-xs font-medium text-primary">
				<CheckIcon class="size-3.5" /> Saved to {output.target}{savedDetail}
			</span>
		{/if}
	</header>

	{#if !output.saved}
		<div class="grid gap-5 p-3">
			<RadioGroup.Root
				class="grid grid-cols-1 gap-3 lg:grid-cols-3"
				aria-label="Where to save {output.dataset.name}"
				bind:value={() => output.destination, (destination) => output.setDestination(destination)}
			>
				<OptionCard value="new" title="New table" description="Saves the data on its own.">
					{#snippet icon()}<CopyPlusIcon class="size-3.5" />{/snippet}
				</OptionCard>
				<OptionCard
					value="append"
					title="Add rows"
					description={suggestion?.suggestion === 'append'
						? `The columns fit “${suggestion.table}”.`
						: 'Puts the rows at the end of an existing table.'}
					suggested={suggestion?.suggestion === 'append'}
					disabled={!hasTables}
				>
					{#snippet icon()}<ListPlusIcon class="size-3.5" />{/snippet}
				</OptionCard>
				<OptionCard
					value="enrich"
					title="Match and add"
					description={suggestion?.suggestion === 'enrich'
						? `Rows in “${suggestion.table}” match this data.`
						: 'Finds matching rows in an existing table and adds data to them.'}
					suggested={suggestion?.suggestion === 'enrich'}
					disabled={!hasTables}
				>
					{#snippet icon()}<MergeIcon class="size-3.5" />{/snippet}
				</OptionCard>
			</RadioGroup.Root>

			{#if output.loading}
				<Working>
					Looking for a table that fits…
					{#if output.progress}
						{output.progress.table} ({output.progress.done + 1} of {output.progress.total})
					{/if}
				</Working>
			{/if}

			{#if output.destination === 'new'}
				<Field.Field>
					<Field.Label for="{id}-name">Table name</Field.Label>
					<Input id="{id}-name" class="max-w-72" bind:value={output.name} />
				</Field.Field>
				<DuplicateOptions duplicates={output.repeated} />
			{:else if !output.loading}
				<Field.Field>
					<Field.Label for="{id}-table">Table</Field.Label>
					<Select.Root
						type="single"
						bind:value={() => output.table, (table) => output.setTable(table)}
					>
						<Select.Trigger id="{id}-table" class="max-w-72">
							<span class="truncate">{output.table || 'Choose a table'}</span>
						</Select.Trigger>
						<Select.Content class="max-h-72">
							<Select.Group>
								{#each output.matches as match (match.table)}
									<Select.Item value={match.table} label={match.table}>
										{match.table}
										<span class="text-muted-foreground">
											{count(match.sharedColumns.length, 'column')} in common
										</span>
									</Select.Item>
								{/each}
							</Select.Group>
						</Select.Content>
					</Select.Root>
				</Field.Field>

				{#if output.destination === 'enrich'}
					<EnrichOptions {output} tableColumns={catalog.get(output.table)?.columns ?? []} />
				{:else if output.match}
					<p class="text-xs text-muted-foreground">
						{#if output.match.sharedColumns.length === 0}
							<span class="text-warning">
								The table and the file have no columns in common, so every new row will be empty in
								the existing columns.
							</span>
						{:else}
							{count(output.match.sharedColumns.length, 'column')} will be filled.
						{/if}
						{#if output.match.newColumns.length > 0}
							New columns: {output.match.newColumns.join(', ')}.
						{/if}
					</p>
					{#if output.match.sharedColumns.length > 0}
						<DuplicateOptions
							duplicates={output.known}
							table={output.table}
							newColumns={output.match.newColumns}
						/>
					{/if}
				{/if}

				{#if output.widened.length > 0}
					<ul class="grid gap-1 text-xs text-warning">
						{#each output.widened as column (column.tableColumn)}
							<li>
								“{column.tableColumn}” changes from {columnTypes[
									column.tableType
								].label.toLowerCase()}
								to {columnTypes[column.combinedType].label.toLowerCase()}, because the file has
								other values in it.
							</li>
						{/each}
					</ul>
				{/if}
			{/if}

			{#if output.error}
				<p class="text-xs text-destructive" role="alert">{output.error}</p>
			{/if}
		</div>
		<div class="border-t">
			<DatasetPreview dataset={output.dataset} rows={5} />
		</div>
	{/if}
</article>
