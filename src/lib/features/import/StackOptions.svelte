<script lang="ts">
	import CheckOption from '#lib/components/CheckOption.svelte';
	import RadioOption from '#lib/components/RadioOption.svelte';
	import * as Field from '#lib/components/ui/field/index.ts';
	import * as RadioGroup from '#lib/components/ui/radio-group/index.ts';
	import type { Combination } from './combination.svelte.ts';

	let { combination }: { combination: Combination } = $props();

	const shared = $derived(combination.sharedColumns);
</script>

<Field.Group>
	<Field.Set>
		<Field.Legend variant="label">Columns</Field.Legend>
		<p class="text-xs text-muted-foreground">
			{#if shared.length > 0}
				In every file: <span class="text-foreground">{shared.join(', ')}</span>
			{:else}
				No column exists in every file.
			{/if}
		</p>
		<RadioGroup.Root bind:value={combination.columns}>
			<RadioOption value="all">Keep all columns and leave gaps where a file has none</RadioOption>
			<RadioOption value="shared" disabled={shared.length === 0}>
				Keep only the columns that every file has
			</RadioOption>
		</RadioGroup.Root>
	</Field.Set>
	<Field.Set>
		<Field.Legend variant="label">Rows</Field.Legend>
		<CheckOption bind:checked={combination.addSource}>
			Add a column with the name of the file
		</CheckOption>
		<CheckOption bind:checked={combination.dropDuplicates}>
			Remove rows that appear more than once
		</CheckOption>
	</Field.Set>
</Field.Group>
