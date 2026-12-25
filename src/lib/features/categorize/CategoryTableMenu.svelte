<script lang="ts">
	import EllipsisIcon from '@lucide/svelte/icons/ellipsis';
	import { toast } from 'svelte-sonner';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { messageOf, type CategoryList } from '#lib/api/index.ts';
	import NameDialog from '#lib/components/NameDialog.svelte';
	import * as AlertDialog from '#lib/components/ui/alert-dialog/index.ts';
	import { buttonVariants } from '#lib/components/ui/button/index.ts';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.ts';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import { useCategories } from './categories.svelte.ts';

	interface Props {
		list: CategoryList;
		disabled: boolean;
	}

	/** Renames and deletes the open category table. */
	let { list, disabled }: Props = $props();

	const catalog = useCatalog();
	const categories = useCategories();
	let renaming = $state(false);
	let deleting = $state(false);

	async function remove() {
		const { id, name } = list;
		try {
			await categories.delete(id);
			// Other windows should not offer its categories any more.
			catalog.valuesChanged();
			toast.success(`Deleted “${name}”`);
			await goto(resolve('/'));
		} catch (error) {
			toast.error(messageOf(error));
		}
	}
</script>

<DropdownMenu.Root>
	<DropdownMenu.Trigger
		{disabled}
		class={buttonVariants({ variant: 'ghost', size: 'icon-sm' })}
		aria-label="Actions for {list.name}"
	>
		<EllipsisIcon />
	</DropdownMenu.Trigger>
	<DropdownMenu.Content align="end">
		<DropdownMenu.Group>
			<DropdownMenu.Item onSelect={() => (renaming = true)}>Rename…</DropdownMenu.Item>
			<DropdownMenu.Item variant="destructive" onSelect={() => (deleting = true)}>
				Delete…
			</DropdownMenu.Item>
		</DropdownMenu.Group>
	</DropdownMenu.Content>
</DropdownMenu.Root>

<NameDialog
	bind:open={renaming}
	title="Rename category table"
	action="Rename"
	name={list.name}
	onsave={(name) => categories.save({ ...list, name })}
/>

<AlertDialog.Root bind:open={deleting}>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>Delete “{list.name}”?</AlertDialog.Title>
			<AlertDialog.Description>
				The categories and everything Fidashy learned from your decisions are removed. This cannot
				be undone. Rows keep the category that they have now.
			</AlertDialog.Description>
		</AlertDialog.Header>
		<AlertDialog.Footer>
			<AlertDialog.Cancel>Cancel</AlertDialog.Cancel>
			<AlertDialog.Action variant="destructive" onclick={remove}>
				Delete category table
			</AlertDialog.Action>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>
