<script lang="ts">
	import EllipsisIcon from '@lucide/svelte/icons/ellipsis';
	import { toast } from 'svelte-sonner';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { messageOf, type Table } from '#lib/api/index.ts';
	import * as AlertDialog from '#lib/components/ui/alert-dialog/index.ts';
	import { Button, buttonVariants } from '#lib/components/ui/button/index.ts';
	import * as Dialog from '#lib/components/ui/dialog/index.ts';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.ts';
	import { Input } from '#lib/components/ui/input/index.ts';
	import RemoveDuplicatesDialog from '#lib/features/duplicates/RemoveDuplicatesDialog.svelte';
	import { quoted } from '#lib/format.ts';
	import { useCatalog } from './catalog.svelte.ts';

	interface Props {
		table: Table;
		/** The structure that shows the table here. */
		structureId?: string;
		/** Takes the table out of that structure. */
		onremove?: () => void;
	}

	let { table, structureId, onremove }: Props = $props();

	const catalog = useCatalog();
	const name = $derived(table.name);
	const users = $derived(catalog.linkedTo(name));
	const isOpen = $derived(
		page.url.pathname.endsWith('/table') && page.url.searchParams.get('name') === name
	);

	const linkEditor = $derived.by(() => {
		const query = new URLSearchParams({ table: name });
		if (structureId) query.set('structure', structureId);
		return `${resolve('/link')}?${query}`;
	});

	let renaming = $state(false);
	let deleting = $state(false);
	let cleaning = $state(false);
	let newName = $state('');
	let error = $state<string | null>(null);

	function startRenaming() {
		newName = name;
		error = null;
		renaming = true;
	}

	async function rename(event: SubmitEvent) {
		event.preventDefault();
		const wasOpen = isOpen;
		const target = newName.trim();
		try {
			await catalog.rename(name, target);
			renaming = false;
			if (wasOpen) {
				await goto(`${resolve('/table')}?name=${encodeURIComponent(target)}`, { replace: true });
			}
		} catch (cause) {
			error = messageOf(cause);
		}
	}

	async function drop() {
		const deleted = name;
		try {
			if (isOpen) await goto(resolve('/'));
			await catalog.drop(deleted);
			toast.success(`Deleted “${deleted}”`);
		} catch (cause) {
			toast.error(messageOf(cause));
		}
	}
</script>

<DropdownMenu.Root>
	<DropdownMenu.Trigger
		class={buttonVariants({ variant: 'ghost', size: 'icon-sm' })}
		aria-label="Actions for {name}"
	>
		<EllipsisIcon />
	</DropdownMenu.Trigger>
	<DropdownMenu.Content align="end" class="w-auto">
		<DropdownMenu.Group>
			{#if table.linked}
				<DropdownMenu.Item onSelect={() => goto(linkEditor)}>Edit links…</DropdownMenu.Item>
			{:else}
				<DropdownMenu.Item onSelect={() => (cleaning = true)}>Remove duplicates…</DropdownMenu.Item>
			{/if}
			<DropdownMenu.Item onSelect={startRenaming}>Rename…</DropdownMenu.Item>
			{#if onremove}
				<DropdownMenu.Item onSelect={onremove}>Remove from structure</DropdownMenu.Item>
			{/if}
			<DropdownMenu.Item variant="destructive" onSelect={() => (deleting = true)}>
				Delete…
			</DropdownMenu.Item>
		</DropdownMenu.Group>
	</DropdownMenu.Content>
</DropdownMenu.Root>

<Dialog.Root bind:open={renaming}>
	<Dialog.Content>
		<form class="contents" onsubmit={rename}>
			<Dialog.Header>
				<Dialog.Title>Rename table</Dialog.Title>
			</Dialog.Header>
			<div class="grid gap-1.5">
				<Input bind:value={newName} aria-label="Table name" aria-invalid={error !== null} />
				{#if error}<p class="text-xs text-destructive">{error}</p>{/if}
			</div>
			<Dialog.Footer>
				<Button variant="outline" onclick={() => (renaming = false)}>Cancel</Button>
				<Button type="submit">Rename</Button>
			</Dialog.Footer>
		</form>
	</Dialog.Content>
</Dialog.Root>

{#if cleaning}
	<RemoveDuplicatesDialog {table} onclose={() => (cleaning = false)} />
{/if}

<AlertDialog.Root bind:open={deleting}>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>Delete “{name}”?</AlertDialog.Title>
			<AlertDialog.Description>
				{#if table.linked}
					The source tables keep all their rows, but the links between the columns are lost.
				{:else}
					The table and all its rows are removed from Fidashy. This cannot be undone. Your CSV files
					are not affected.
					{#if users.length > 0}
						The rows also disappear from {quoted(users)}, which {users.length === 1 ? 'is' : 'are'} linked
						to this table.
					{/if}
				{/if}
			</AlertDialog.Description>
		</AlertDialog.Header>
		<AlertDialog.Footer>
			<AlertDialog.Cancel>Cancel</AlertDialog.Cancel>
			<AlertDialog.Action variant="destructive" onclick={drop}>Delete table</AlertDialog.Action>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>
