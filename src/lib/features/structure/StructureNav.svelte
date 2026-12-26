<script lang="ts">
	import LayoutGridIcon from '@lucide/svelte/icons/layout-grid';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import { page } from '$app/state';
	import * as Sidebar from '#lib/components/ui/sidebar/index.ts';
	import SidebarSection from '#lib/features/shell/SidebarSection.svelte';
	import NewStructure from './NewStructure.svelte';
	import { structureLink } from './open.ts';
	import StructureMenu from './StructureMenu.svelte';
	import { useStructures } from './structures.svelte.ts';

	/** The structures in the sidebar. */
	const structures = useStructures();
	const openId = $derived(page.route.id === '/structure' ? page.url.searchParams.get('id') : null);

	let creating = $state(false);
</script>

<SidebarSection title="Structures" count={structures.all.length}>
	{#each structures.all as structure (structure.id)}
		<Sidebar.MenuItem>
			<Sidebar.MenuButton isActive={openId === structure.id}>
				{#snippet child({ props })}
					<a href={structureLink(structure.id)} title={structure.name} {...props}>
						<LayoutGridIcon />
						<span class="truncate">{structure.name}</span>
					</a>
				{/snippet}
			</Sidebar.MenuButton>
			<StructureMenu {structure}>
				{#snippet trigger({ props, icon })}
					<Sidebar.MenuAction showOnHover {...props}>{@render icon()}</Sidebar.MenuAction>
				{/snippet}
			</StructureMenu>
		</Sidebar.MenuItem>
	{/each}
	<Sidebar.MenuItem>
		<Sidebar.MenuButton class="text-muted-foreground" onclick={() => (creating = true)}>
			<PlusIcon /> New structure
		</Sidebar.MenuButton>
	</Sidebar.MenuItem>
</SidebarSection>

<NewStructure bind:open={creating} />
