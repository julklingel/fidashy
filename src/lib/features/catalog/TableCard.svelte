<script lang="ts">
	import { resolve } from '$app/paths';
	import type { Table } from '#lib/api/index.ts';
	import { count } from '#lib/format.ts';
	import { cn } from '#lib/utils.ts';
	import { columnTypes } from './column-type.ts';
	import ColumnTypeIcon from './ColumnTypeIcon.svelte';
	import { normalize } from './links.ts';
	import TableMenu from './TableMenu.svelte';

	interface Props {
		table: Table;
		/** Normalized names of columns that other tables have too. */
		shared: Set<string>;
		/** Normalized name that is highlighted in all tables. */
		highlighted: string | null;
		onhighlight: (name: string | null) => void;
	}

	let { table, shared, highlighted, onhighlight }: Props = $props();
</script>

<article class="overflow-hidden rounded-lg border bg-card">
	<header class="flex items-start gap-2 border-b py-2.5 pr-2 pl-3">
		<div class="min-w-0 flex-1">
			<h2 class="truncate font-medium">
				<a
					class="rounded-sm outline-none hover:underline focus-visible:ring-2 focus-visible:ring-ring/50"
					href="{resolve('/table')}?name={encodeURIComponent(table.name)}"
				>
					{table.name}
				</a>
			</h2>
			<p class="text-xs text-muted-foreground tabular-nums">
				{count(table.rowCount, 'row')}, {count(table.columns.length, 'column')}
			</p>
		</div>
		<TableMenu name={table.name} />
	</header>
	<ul class="py-1">
		{#each table.columns as column (column.name)}
			{const name = $derived(normalize(column.name))}
			{const isShared = $derived(shared.has(name))}
			<li
				class={cn(
					'flex items-center gap-2 px-3 py-1 transition-colors',
					isShared && highlighted === name && 'bg-accent text-accent-foreground'
				)}
				onpointerenter={() => onhighlight(isShared ? name : null)}
				onpointerleave={() => onhighlight(null)}
			>
				<ColumnTypeIcon type={column.type} />
				<span class="min-w-0 truncate" data-selectable title={column.name}>{column.name}</span>
				{#if isShared}
					<span
						class="size-1.5 shrink-0 rounded-full bg-primary-strong"
						title="Other tables have this column too"
					></span>
				{/if}
				<span class="ml-auto shrink-0 text-xs text-muted-foreground">
					{columnTypes[column.type].label}
				</span>
			</li>
		{/each}
	</ul>
</article>
