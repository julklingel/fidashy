<script lang="ts" generics="Result">
	import CheckOption from '#lib/components/CheckOption.svelte';
	import RadioOption from '#lib/components/RadioOption.svelte';
	import * as Field from '#lib/components/ui/field/index.ts';
	import * as RadioGroup from '#lib/components/ui/radio-group/index.ts';
	import type { Duplicates } from './duplicates.svelte.ts';

	interface Props {
		duplicates: Duplicates<Result>;
		/** Describes the choice to compare all columns. */
		all?: string;
		disabled?: boolean;
	}

	/** What makes a row a duplicate. */
	let { duplicates, all = 'All columns are the same', disabled = false }: Props = $props();
</script>

<Field.Set {disabled}>
	<Field.Legend variant="label">A row is a duplicate when</Field.Legend>
	<RadioGroup.Root
		aria-label="A row is a duplicate when"
		{disabled}
		bind:value={() => duplicates.compareBy, (value) => duplicates.setCompareBy(value)}
	>
		<RadioOption value="all">
			{all}
		</RadioOption>
		<RadioOption value="chosen">Only these columns are the same</RadioOption>
	</RadioGroup.Root>
	{#if duplicates.compareBy === 'chosen'}
		<div class="flex max-h-32 flex-wrap gap-x-5 gap-y-2 overflow-y-auto pl-6">
			{#each duplicates.columns as column (column)}
				<CheckOption
					bind:checked={
						() => duplicates.chosen.includes(column),
						(checked) =>
							duplicates.setChosen(
								checked
									? [...duplicates.chosen, column]
									: duplicates.chosen.filter((name) => name !== column)
							)
					}
				>
					{column}
				</CheckOption>
			{/each}
		</div>
	{/if}
</Field.Set>
