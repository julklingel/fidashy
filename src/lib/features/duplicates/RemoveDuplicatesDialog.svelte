<script lang="ts">
	import { toast } from 'svelte-sonner';
	import type { Table } from '#lib/api/index.ts';
	import RadioOption from '#lib/components/RadioOption.svelte';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import * as Field from '#lib/components/ui/field/index.ts';
	import * as RadioGroup from '#lib/components/ui/radio-group/index.ts';
	import Working from '#lib/components/Working.svelte';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import { useCategories } from '#lib/features/categorize/categories.svelte.ts';
	import { count, formatNumber, quoted } from '#lib/format.ts';
	import CompareOptions from './CompareOptions.svelte';
	import DuplicateExamples from './DuplicateExamples.svelte';
	import { Removal } from './removal.svelte.ts';

	interface Props {
		table: Table;
		onclose: () => void;
	}

	/** Removes duplicates from a table after showing them. Mount it to open it. */
	let { table, onclose }: Props = $props();

	const catalog = useCatalog();
	const categories = useCategories();
	// It is mounted for one table, so the first value is the right one.
	// svelte-ignore state_referenced_locally
	const ignored = categories.resultColumns(table).union(categories.originColumns(table));
	// svelte-ignore state_referenced_locally
	const removal = new Removal(table, ignored);
	const { duplicates } = removal;

	const result = $derived(duplicates.result);
	const users = $derived(catalog.linkedTo(table.name));

	function close() {
		if (!removal.busy) onclose();
	}

	async function remove() {
		const { name } = table;
		const removed = await removal.run();
		if (removed === null) return;
		// The table is shown anew after the refresh, together with this dialog.
		onclose();
		toast.success(`Removed ${count(removed, 'duplicate')} from “${name}”`);
		await catalog.refresh();
	}
</script>

<Dialog.Root open onOpenChange={(open) => !open && close()}>
	<Dialog.Content class="max-h-[calc(100svh-2rem)] overflow-y-auto sm:max-w-3xl">
		<Dialog.Header>
			<Dialog.Title>Remove duplicates from “{table.name}”</Dialog.Title>
			<Dialog.Description>
				One of the rows that are the same stays, and the others are deleted.
			</Dialog.Description>
		</Dialog.Header>

		<CompareOptions
			{duplicates}
			all={ignored.size > 0
				? 'All columns are the same, apart from the categories'
				: 'All columns are the same'}
			disabled={removal.busy}
		/>
		{#if duplicates.compareBy === 'chosen'}
			<Field.Set disabled={removal.busy}>
				<Field.Legend variant="label">Which row stays?</Field.Legend>
				<RadioGroup.Root
					aria-label="Which row stays?"
					disabled={removal.busy}
					bind:value={() => removal.keep, (value) => removal.setKeep(value)}
				>
					<RadioOption value="first">The first one, which was added earliest</RadioOption>
					<RadioOption value="last">The last one, which was added most recently</RadioOption>
				</RadioGroup.Root>
			</Field.Set>
		{/if}

		{#if removal.busy}
			<Working>Removing the duplicates…</Working>
		{:else if duplicates.checking}
			<Working>Looking for duplicate rows…</Working>
		{:else}
			<div class="grid min-w-0 gap-2 text-muted-foreground" role="status">
				{#if duplicates.error}
					<p class="text-destructive">{duplicates.error}</p>
				{:else if !duplicates.possible}
					<p class="text-warning">Choose at least one column.</p>
				{:else if result && result.removed === 0}
					<p>No duplicates found in {count(result.rows, 'row')}.</p>
				{:else if result}
					<p>
						<span class="font-medium text-foreground">
							{formatNumber(result.removed)} of {count(result.rows, 'row')} will be removed.
						</span>
						This cannot be undone.
						{#if users.length > 0}
							They also disappear from {quoted(users)}, which {users.length === 1 ? 'is' : 'are'}
							linked to this table.
						{/if}
					</p>
					<DuplicateExamples columns={table.columns} sets={result.examples} />
				{/if}
			</div>
		{/if}
		{#if removal.error}<p class="text-destructive" role="alert">{removal.error}</p>{/if}

		<Dialog.Footer>
			<Button variant="outline" disabled={removal.busy} onclick={close}>Cancel</Button>
			<Button
				variant="destructive"
				disabled={!result || result.removed === 0 || removal.busy}
				onclick={remove}
			>
				{result && result.removed > 0
					? `Remove ${count(result.removed, 'row')}`
					: 'Remove duplicates'}
			</Button>
		</Dialog.Footer>
	</Dialog.Content>
</Dialog.Root>
