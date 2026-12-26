<script lang="ts">
	import { goto } from '$app/navigation';
	import NameDialog from '#lib/components/NameDialog.svelte';
	import { structureLink } from './open.ts';
	import { useStructures } from './structures.svelte.ts';

	/** Asks for a name, and then creates and opens a structure. */
	let { open = $bindable() }: { open: boolean } = $props();

	const structures = useStructures();

	async function create(name: string) {
		const { id } = await structures.create(name);
		await goto(structureLink(id));
	}
</script>

<NameDialog bind:open title="New structure" action="Create" onsave={create} />
