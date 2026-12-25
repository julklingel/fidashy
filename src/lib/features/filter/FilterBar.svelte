<script lang="ts">
	import ListFilterIcon from '@lucide/svelte/icons/list-filter';
	import XIcon from '@lucide/svelte/icons/x';
	import type { Filter } from '#lib/api/index.ts';
	import { buttonVariants } from '#lib/components/ui/button/index.ts';
	import FilterPopover from './FilterPopover.svelte';
	import { withFilter } from './filters.ts';
	import { describeFilter, type FilterTable } from './operators.ts';

	interface Props {
		table: FilterTable;
		filters: Filter[];
		/** Applies the filters. Returns an error to show, or null. */
		onchange: (filters: Filter[]) => Promise<string | null>;
	}

	/** Filters for the rows of a table. A click on one edits it. */
	let { table, filters, onchange }: Props = $props();
</script>

<div class="flex min-w-0 flex-wrap items-center gap-1.5">
	{#each filters as filter (filter)}
		{const description = $derived(describeFilter(filter, table.columns))}
		<span
			class="flex h-6 max-w-full items-center rounded-md bg-accent text-xs text-accent-foreground"
		>
			<FilterPopover
				class="h-full max-w-64 truncate rounded-md pl-2 outline-none focus-visible:ring-2 focus-visible:ring-ring/50"
				title={description}
				{table}
				{filter}
				onsubmit={(next) => onchange(withFilter(filters, next, filter))}
			>
				{description}
			</FilterPopover>
			<button
				type="button"
				class="grid h-full w-6 shrink-0 place-items-center rounded-md outline-none focus-visible:ring-2 focus-visible:ring-ring/50"
				aria-label="Remove filter {description}"
				onclick={() => void onchange(filters.filter((other) => other !== filter))}
			>
				<XIcon class="size-3" />
			</button>
		</span>
	{/each}

	<FilterPopover
		class={buttonVariants({ variant: 'outline', size: 'sm' })}
		{table}
		onsubmit={(added) => onchange(withFilter(filters, added))}
	>
		<ListFilterIcon data-icon="inline-start" /> Add filter
	</FilterPopover>
</div>
