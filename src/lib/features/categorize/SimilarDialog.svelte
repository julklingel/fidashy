<script lang="ts">
	import CheckOption from '#lib/components/CheckOption.svelte';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import { count } from '#lib/format.ts';
	import type { CategoryEditing } from './editing.svelte.ts';

	/** Offers to give similar rows the category that was just chosen. */
	let { editing }: { editing: CategoryEditing } = $props();

	const proposal = $derived(editing.proposal);
	const rows = $derived(
		(proposal?.groups ?? [])
			.filter((group) => editing.ticked.includes(group.pattern))
			.reduce((sum, group) => sum + group.rows, 0)
	);
</script>

<Dialog.Root
	bind:open={() => proposal !== null, (open) => !open && !editing.busy && (editing.proposal = null)}
>
	<Dialog.Content class="sm:max-w-xl">
		{#if proposal}
			<Dialog.Header>
				<Dialog.Title>Also change similar rows?</Dialog.Title>
				<Dialog.Description>
					The row is now in “{proposal.label}”. New rows like the ones you tick here will get this
					category too. Rows that you categorized yourself stay as they are.
				</Dialog.Description>
			</Dialog.Header>
			<div class="-mx-1 grid max-h-[50svh] gap-3 overflow-y-auto px-1 py-0.5">
				{#each proposal.groups as group (group.pattern)}
					<CheckOption
						bind:checked={
							() => editing.ticked.includes(group.pattern),
							(checked) =>
								(editing.ticked = checked
									? [...editing.ticked, group.pattern]
									: editing.ticked.filter((pattern) => pattern !== group.pattern))
						}
					>
						<span class="grid min-w-0 gap-0.5">
							<span class="line-clamp-2 break-words">{group.example}</span>
							<span class="text-xs text-muted-foreground">
								{count(group.rows, 'row')}, now {group.current
									? `in “${group.current}”`
									: 'without a category'}
							</span>
						</span>
					</CheckOption>
				{/each}
			</div>
			<Dialog.Footer>
				<Button variant="outline" disabled={editing.busy} onclick={() => (editing.proposal = null)}>
					Only this row
				</Button>
				<Button disabled={rows === 0 || editing.busy} onclick={() => editing.acceptProposal()}>
					Change {count(rows, 'row')}
				</Button>
			</Dialog.Footer>
		{/if}
	</Dialog.Content>
</Dialog.Root>
