<script lang="ts">
	import { Checkbox } from '#lib/components/ui/checkbox/index.ts';
	import * as RadioGroup from '#lib/components/ui/radio-group/index.ts';
	import type { Combination } from './combination.svelte.ts';

	let { combination }: { combination: Combination } = $props();

	const shared = $derived(combination.sharedColumns);
</script>

<section class="grid gap-5">
	<div class="grid gap-2">
		<h2 class="font-medium">Columns</h2>
		<p class="text-xs text-muted-foreground">
			{#if shared.length > 0}
				In every file: <span class="text-foreground">{shared.join(', ')}</span>
			{:else}
				No column exists in every file.
			{/if}
		</p>
		<RadioGroup.Root bind:value={combination.columns}>
			<label class="flex items-center gap-2">
				<RadioGroup.Item value="all" /> Keep all columns and leave gaps where a file has none
			</label>
			<label class={['flex items-center gap-2', shared.length === 0 && 'opacity-50']}>
				<RadioGroup.Item value="shared" disabled={shared.length === 0} />
				Keep only the columns that every file has
			</label>
		</RadioGroup.Root>
	</div>
	<div class="grid gap-3">
		<h2 class="font-medium">Rows</h2>
		<label class="flex items-center gap-2">
			<Checkbox bind:checked={combination.addSource} /> Add a column with the name of the file
		</label>
		<label class="flex items-center gap-2">
			<Checkbox bind:checked={combination.dropDuplicates} /> Remove rows that appear more than once
		</label>
	</div>
</section>
