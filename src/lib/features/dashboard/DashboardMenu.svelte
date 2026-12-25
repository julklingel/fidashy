<script lang="ts">
	import EllipsisIcon from '@lucide/svelte/icons/ellipsis';
	import type { Snippet } from 'svelte';
	import { toast } from 'svelte-sonner';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { messageOf, type Dashboard } from '#lib/api/index.ts';
	import * as AlertDialog from '#lib/components/ui/alert-dialog/index.ts';
	import * as DropdownMenu from '#lib/components/ui/dropdown-menu/index.ts';
	import { useDashboards } from './dashboards.svelte.ts';
	import NameDialog from '#lib/components/NameDialog.svelte';

	interface Props {
		dashboard: Dashboard;
		/** The button that opens the menu. */
		trigger: Snippet<[{ props: Record<string, unknown>; icon: Snippet }]>;
	}

	let { dashboard, trigger }: Props = $props();

	const dashboards = useDashboards();

	let renaming = $state(false);
	let deleting = $state(false);

	async function remove() {
		const { id, name } = dashboard;
		const isOpen = page.route.id === '/dashboard' && page.url.searchParams.get('id') === id;
		try {
			if (isOpen) await goto(resolve('/'));
			await dashboards.delete(id);
			toast.success(`Deleted “${name}”`);
		} catch (cause) {
			toast.error(messageOf(cause));
		}
	}
</script>

{#snippet icon()}<EllipsisIcon />{/snippet}

<DropdownMenu.Root>
	<DropdownMenu.Trigger aria-label="Actions for {dashboard.name}">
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

<NameDialog
	bind:open={renaming}
	title="Rename dashboard"
	action="Rename"
	name={dashboard.name}
	onsave={(name) => dashboards.rename(dashboard.id, name)}
/>

<AlertDialog.Root bind:open={deleting}>
	<AlertDialog.Content>
		<AlertDialog.Header>
			<AlertDialog.Title>Delete “{dashboard.name}”?</AlertDialog.Title>
			<AlertDialog.Description>
				The dashboard and its charts are removed. This cannot be undone. Your tables stay as they
				are.
			</AlertDialog.Description>
		</AlertDialog.Header>
		<AlertDialog.Footer>
			<AlertDialog.Cancel>Cancel</AlertDialog.Cancel>
			<AlertDialog.Action variant="destructive" onclick={remove}>
				Delete dashboard
			</AlertDialog.Action>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>
