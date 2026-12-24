<script lang="ts">
	import ArrowLeftRightIcon from '@lucide/svelte/icons/arrow-left-right';
	import Working from '#lib/components/Working.svelte';
	import { Checkbox } from '#lib/components/ui/checkbox/index.ts';
	import * as RadioGroup from '#lib/components/ui/radio-group/index.ts';
	import * as Select from '#lib/components/ui/select/index.ts';
	import { count, formatNumber, formatPercent } from '#lib/format.ts';
	import ColumnSelect from '#lib/features/catalog/ColumnSelect.svelte';
	import type { Combination } from './combination.svelte.ts';

	let { combination }: { combination: Combination } = $props();

	const base = $derived(combination.base);
</script>

{#if base}
	<section class="grid gap-5">
		<div class="grid gap-2">
			<h2 class="font-medium">Main file</h2>
			<p class="text-xs text-muted-foreground">
				The other files add their columns to the rows of this one.
			</p>
			<Select.Root
				type="single"
				bind:value={() => combination.baseId, (id) => void combination.setBase(id)}
			>
				<Select.Trigger class="w-72" aria-label="Main file">
					<span class="truncate">{base.name}</span>
				</Select.Trigger>
				<Select.Content>
					{#each combination.datasets as dataset (dataset.id)}
						<Select.Item value={dataset.id} label={dataset.name}>
							{dataset.name}
							<span class="text-muted-foreground">{count(dataset.rowCount, 'row')}</span>
						</Select.Item>
					{/each}
				</Select.Content>
			</Select.Root>
		</div>

		<div class="grid gap-2">
			<h2 class="font-medium">Matching columns</h2>
			{#each combination.links as link (link.dataset.id)}
				{const check = $derived(combination.checks.get(link.dataset.id))}
				<div class="grid gap-2 rounded-lg border bg-card p-3">
					<label class="flex items-center gap-2 font-medium">
						<Checkbox
							bind:checked={
								() => link.included,
								(included) => {
									link.included = included;
									void combination.check();
								}
							}
						/>
						{link.dataset.name}
					</label>
					{#if link.included}
						<div class="grid grid-cols-[1fr_auto_1fr] items-center gap-2">
							<ColumnSelect
								columns={base.columns}
								value={link.baseKey}
								label="Column in {base.name}"
								onchange={(name) => {
									link.baseKey = name;
									void combination.check();
								}}
							/>
							<ArrowLeftRightIcon class="size-3.5 text-muted-foreground" />
							<ColumnSelect
								columns={link.dataset.columns}
								value={link.key}
								label="Column in {link.dataset.name}"
								onchange={(name) => {
									link.key = name;
									void combination.check();
								}}
							/>
						</div>
						{#if !link.complete}
							<p class="text-xs text-warning">
								No obvious match was found. Choose the columns that belong together.
							</p>
						{:else if combination.checking}
							<Working>Counting the rows that match…</Working>
						{:else if check}
							<p
								class={[
									'text-xs',
									check.matchedLeftRows === 0 ? 'text-warning' : 'text-muted-foreground'
								]}
							>
								{formatNumber(check.matchedLeftRows)} of {count(check.leftRows, 'row')} in {base.name}
								find a match ({formatPercent(check.matchedLeftRows, check.leftRows)}).
							</p>
							{#if check.repeatedRightKeys > 0 && check.joinedRows > check.leftRows}
								<p class="text-xs text-warning">
									{count(check.repeatedRightKeys, 'value')} in {link.dataset.name}
									{check.repeatedRightKeys === 1 ? 'appears' : 'appear'} more than once, so
									{base.name} grows from {formatNumber(check.leftRows)} to
									{count(check.joinedRows, 'row')}.
								</p>
							{/if}
						{/if}
					{/if}
				</div>
			{/each}
		</div>

		<div class="grid gap-2">
			<h2 class="font-medium">Rows to keep</h2>
			<RadioGroup.Root bind:value={combination.rows}>
				<label class="flex items-center gap-2">
					<RadioGroup.Item value="base" /> All rows of {base.name}
				</label>
				<label class="flex items-center gap-2">
					<RadioGroup.Item value="matched" /> Only rows with a match in every file
				</label>
				<label class="flex items-center gap-2">
					<RadioGroup.Item value="all" /> All rows of all files
				</label>
			</RadioGroup.Root>
		</div>
	</section>
{/if}
