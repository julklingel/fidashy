<script lang="ts">
	import { SvelteSet } from 'svelte/reactivity';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import ColumnsMenu from '#lib/features/catalog/ColumnsMenu.svelte';
	import { count } from '#lib/format.ts';
	import { useCategories } from './categories.svelte.ts';
	import type { CategoryEditing, Proposal } from './editing.svelte.ts';
	import { selectionOf } from './selection.ts';
	import { SimilarColumns } from './similar-columns.svelte.ts';
	import SimilarTable from './SimilarTable.svelte';

	interface Props {
		editing: CategoryEditing;
		proposal: Proposal;
	}

	/** Offers to give similar rows the category that was just chosen. Mount it to open it. */
	let { editing, proposal }: Props = $props();

	const catalog = useCatalog();
	const categories = useCategories();

	const table = $derived(catalog.get(proposal.table));
	/** The category has a column of its own already. */
	const choices = $derived.by(() => {
		if (!table) return [];
		const results = categories.resultColumns(table);
		return table.columns.filter(({ name }) => !results.has(name));
	});
	// A new proposal opens a new dialog.
	// svelte-ignore state_referenced_locally
	const preview = new SimilarColumns(proposal);
	const columns = $derived(
		preview.columns.map((name) => ({
			name,
			type: table?.columns.find((column) => column.name === name)?.type ?? ('text' as const)
		}))
	);

	const unticked = new SvelteSet<number>();
	const selection = $derived(selectionOf(proposal.groups, unticked));

	function close() {
		if (!editing.busy) editing.proposal = null;
	}
</script>

<Dialog.Root open onOpenChange={(open) => !open && close()}>
	<Dialog.Content class="sm:max-w-4xl">
		<Dialog.Header>
			<Dialog.Title>Also put these rows in “{proposal.label}”?</Dialog.Title>
			<Dialog.Description>
				{#if proposal.groups.length > 1}
					There are {proposal.groups.length} kinds of rows, with the most similar ones first.
				{/if}
				Untick the rows that do not belong there. Fidashy remembers the kinds of rows that you leave ticked,
				for new rows as well.
			</Dialog.Description>
		</Dialog.Header>
		<div class="flex min-w-0 flex-col gap-2">
			<div class="self-end">
				<ColumnsMenu
					{choices}
					chosen={preview.wanted}
					note="Only shown here. The same rows stay similar."
					onchange={(names) => preview.choose(names)}
				/>
			</div>
			<SimilarTable {columns} groups={preview.groups} {unticked} />
		</div>
		<Dialog.Footer>
			<Button variant="outline" disabled={editing.busy} onclick={close}>Only the one row</Button>
			<Button
				disabled={selection.rowCount === 0 || editing.busy}
				onclick={() => editing.acceptProposal(selection)}
			>
				Change {count(selection.rowCount, 'row')}
			</Button>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>
