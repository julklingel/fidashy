<script lang="ts">
	import { SvelteSet } from 'svelte/reactivity';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import { count } from '#lib/format.ts';
	import type { CategoryEditing, Proposal } from './editing.svelte.ts';
	import { selectionOf } from './selection.ts';
	import SimilarTable from './SimilarTable.svelte';

	interface Props {
		editing: CategoryEditing;
		proposal: Proposal;
	}

	/** Offers to give similar rows the category that was just chosen. Mount it to open it. */
	let { editing, proposal }: Props = $props();

	const unticked = new SvelteSet<number>();
	const selection = $derived(selectionOf(proposal.groups, unticked));

	function close() {
		if (!editing.busy) editing.proposal = null;
	}
</script>

<Dialog.Root open onOpenChange={(open) => !open && close()}>
	<Dialog.Content class="sm:max-w-3xl">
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
		<SimilarTable columns={proposal.columns} groups={proposal.groups} {unticked} />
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
