<script lang="ts">
	import EllipsisIcon from '@lucide/svelte/icons/ellipsis';
	import type { Snippet } from 'svelte';
	import * as AlertDialog from '#lib/components/ui/alert-dialog/index.ts';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.ts';
	import NameDialog from './NameDialog.svelte';

	interface Props {
		/** What the entry is, such as “dashboard”. */
		kind: string;
		name: string;
		/** What happens when it is deleted. */
		warning: string;
		/** The button that opens the menu. */
		trigger: Snippet<[{ props: Record<string, unknown>; icon: Snippet }]>;
		/** Errors are shown in the dialog. */
		onrename: (name: string) => Promise<void>;
		ondelete: () => void;
	}

	/** Renames and deletes something that the user has created and named. */
	let { kind, name, warning, trigger, onrename, ondelete }: Props = $props();

	let renaming = $state(false);
	let deleting = $state(false);
</script>

{#snippet icon()}<EllipsisIcon />{/snippet}

<DropdownMenu.Root>
	<DropdownMenu.Trigger aria-label="Actions for {name}">
		{#snippet child({ props })}{@render trigger({ props, icon })}{/snippet}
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

<NameDialog bind:open={renaming} title="Rename {kind}" action="Rename" {name} onsave={onrename} />

<AlertDialog.Root bind:open={deleting}>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>Delete “{name}”?</AlertDialog.Title>
			<AlertDialog.Description>{warning}</AlertDialog.Description>
		</AlertDialog.Header>
		<AlertDialog.Footer>
			<AlertDialog.Cancel>Cancel</AlertDialog.Cancel>
			<AlertDialog.Action variant="destructive" onclick={ondelete}>
				Delete {kind}
			</AlertDialog.Action>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>
