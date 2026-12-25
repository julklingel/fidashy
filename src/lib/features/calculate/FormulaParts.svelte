<script lang="ts">
	import type { FormulaFunction, TableColumn } from '#lib/api/index.ts';
	import { Input } from '#lib/components/ui/input/index.ts';
	import * as Tabs from '#lib/components/ui/tabs/index.ts';
	import ColumnTypeIcon from '#lib/features/catalog/ColumnTypeIcon.svelte';
	import { findFunctions, groups } from './examples.ts';

	interface Props {
		columns: TableColumn[];
		functions: FormulaFunction[];
		oncolumn: (name: string) => void;
		onfunction: (picked: FormulaFunction) => void;
	}

	/** The columns and functions that a formula can use. A click inserts one. */
	let { columns, functions, oncolumn, onfunction }: Props = $props();

	let search = $state('');
	const found = $derived(findFunctions(functions, search));

	const item =
		'w-full rounded-md px-2 py-1 text-left text-xs outline-none hover:bg-accent focus-visible:ring-2 focus-visible:ring-ring/50 focus-visible:ring-inset';
</script>

<Tabs.Root value="columns" class="min-w-0">
	<Tabs.List class="w-full">
		<Tabs.Trigger value="columns">Columns</Tabs.Trigger>
		<Tabs.Trigger value="functions">Functions</Tabs.Trigger>
	</Tabs.List>
	<Tabs.Content value="columns" class="h-56 overflow-y-auto rounded-md border p-1">
		{#each columns as { name, type } (name)}
			<button
				type="button"
				class="{item} flex items-center gap-2"
				title="Insert [{name}]"
				onclick={() => oncolumn(name)}
			>
				<ColumnTypeIcon {type} />
				<span class="truncate">{name}</span>
			</button>
		{/each}
	</Tabs.Content>
	<Tabs.Content value="functions" class="flex h-56 flex-col rounded-md border">
		<div class="border-b p-1">
			<Input
				type="search"
				bind:value={search}
				placeholder="Find a function"
				aria-label="Find a function"
				onkeydown={(event) => event.key === 'Enter' && event.preventDefault()}
			/>
		</div>
		<div class="min-h-0 flex-1 overflow-y-auto p-1">
			{#each groups as { id, label } (id)}
				{const members = $derived(found.filter(({ group }) => group === id))}
				{#if members.length > 0}
					<h3 class="px-2 pt-2 pb-1 text-xs font-medium text-muted-foreground">{label}</h3>
					{#each members as member (member.name)}
						<button
							type="button"
							class={item}
							title="Insert {member.example}"
							onclick={() => onfunction(member)}
						>
							<span class="font-mono font-medium">{member.name}</span>
							<span class="block text-muted-foreground">{member.description}</span>
						</button>
					{/each}
				{/if}
			{/each}
			{#if found.length === 0}
				<p class="px-2 py-1 text-xs text-muted-foreground">No function fits “{search}”.</p>
			{/if}
		</div>
	</Tabs.Content>
</Tabs.Root>
