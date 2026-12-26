<script lang="ts">
	import { SvelteSet } from 'svelte/reactivity';
	import { messageOf, type Structure, type Table } from '#lib/api/index.ts';
	import CheckOption from '#lib/components/CheckOption.svelte';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import { Input } from '#lib/components/ui/input/index.ts';
	import TableIcon from '#lib/features/catalog/TableIcon.svelte';
	import { count } from '#lib/format.ts';
	import { useStructures } from './structures.svelte.ts';

	interface Props {
		structure: Structure;
		/** The tables that are not in the structure yet. */
		tables: Table[];
		onclose: () => void;
	}

	let { structure, tables, onclose }: Props = $props();

	const structures = useStructures();
	const chosen = new SvelteSet<string>();

	let search = $state('');
	let error = $state<string | null>(null);

	const term = $derived(search.trim().toLowerCase());
	const found = $derived(tables.filter((table) => table.name.toLowerCase().includes(term)));
	const allChosen = $derived(found.length > 0 && found.every((table) => chosen.has(table.name)));

	function choose(names: string[], isChosen: boolean) {
		for (const name of names) {
			if (isChosen) chosen.add(name);
			else chosen.delete(name);
		}
	}

	async function add() {
		try {
			await structures.addTables(structure.id, [...chosen]);
			onclose();
		} catch (cause) {
			error = messageOf(cause);
		}
	}
</script>

<Dialog.Root open onOpenChange={onclose}>
	<Dialog.Content>
		<Dialog.Header>
			<Dialog.Title>Add tables</Dialog.Title>
			<Dialog.Description>
				Choose the tables that you want to see in “{structure.name}”. A table can be in several
				structures.
			</Dialog.Description>
		</Dialog.Header>
		<Input type="search" placeholder="Find a table" aria-label="Find a table" bind:value={search} />
		{#if found.length > 0}
			<!-- The padding has room for the area around each checkbox that reacts to clicks. -->
			<div class="-mx-3 grid max-h-72 gap-3 overflow-y-auto px-3 py-2">
				<CheckOption
					bind:checked={
						() => allChosen,
						(checked) =>
							choose(
								found.map((table) => table.name),
								checked
							)
					}
				>
					Select all
				</CheckOption>
				{#each found as table (table.name)}
					<CheckOption
						bind:checked={() => chosen.has(table.name), (checked) => choose([table.name], checked)}
					>
						<TableIcon {table} class="size-4 shrink-0 text-muted-foreground" />
						<span class="min-w-0 truncate" title={table.name}>{table.name}</span>
						<span class="shrink-0 text-xs text-muted-foreground tabular-nums">
							{count(table.rowCount, 'row')}
						</span>
					</CheckOption>
				{/each}
			</div>
		{:else}
			<p class="py-4 text-center text-muted-foreground">No table contains “{search.trim()}”.</p>
		{/if}
		{#if error}<p class="text-xs text-destructive">{error}</p>{/if}
		<Dialog.Footer>
			<Button variant="outline" onclick={onclose}>Cancel</Button>
			<Button disabled={chosen.size === 0} onclick={add}>
				{chosen.size === 0 ? 'Add tables' : `Add ${count(chosen.size, 'table')}`}
			</Button>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>
