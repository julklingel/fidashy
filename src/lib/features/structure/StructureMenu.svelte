<script lang="ts">
	import type { ComponentProps } from 'svelte';
	import { toast } from 'svelte-sonner';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import { messageOf, type Structure } from '#lib/api/index.ts';
	import EntryMenu from '#lib/components/EntryMenu.svelte';
	import { useStructures } from './structures.svelte.ts';

	interface Props {
		structure: Structure;
		/** The button that opens the menu. */
		trigger: ComponentProps<typeof EntryMenu>['trigger'];
	}

	let { structure, trigger }: Props = $props();

	const structures = useStructures();

	async function remove() {
		const { id, name } = structure;
		const isOpen = page.route.id === '/structure' && page.url.searchParams.get('id') === id;
		try {
			await structures.delete(id);
			toast.success(`Deleted “${name}”`);
			// Only now, because the start page opens one of the structures that are left.
			if (isOpen) await goto(resolve('/'), { replace: true });
		} catch (cause) {
			toast.error(messageOf(cause));
		}
	}
</script>

<EntryMenu
	kind="structure"
	name={structure.name}
	warning="Only the structure is removed. Its tables, their rows and their links stay as they are."
	{trigger}
	onrename={(name) => structures.rename(structure.id, name)}
	ondelete={remove}
/>
