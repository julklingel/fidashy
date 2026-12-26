<script lang="ts">
	import MoonIcon from '@lucide/svelte/icons/moon';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import TagsIcon from '@lucide/svelte/icons/tags';
	import SparklesIcon from '@lucide/svelte/icons/sparkles';
	import SunIcon from '@lucide/svelte/icons/sun';
	import { mode, toggleMode } from 'mode-watcher';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import Logo from '#lib/components/Logo.svelte';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Sidebar from '#lib/components/ui/sidebar/index.ts';
	import { useAi } from '#lib/features/ai/ai.svelte.ts';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import TableIcon from '#lib/features/catalog/TableIcon.svelte';
	import { useCategories } from '#lib/features/categorize/categories.svelte.ts';
	import DashboardNav from '#lib/features/dashboard/DashboardNav.svelte';
	import { useImportSession } from '#lib/features/import/session.svelte.ts';
	import StructureNav from '#lib/features/structure/StructureNav.svelte';
	import { formatCompact, formatPercent } from '#lib/format.ts';
	import SidebarSection from './SidebarSection.svelte';
	import { SPLASH_TARGET } from './splash.ts';

	const ai = useAi();
	const catalog = useCatalog();
	const categories = useCategories();
	const session = useImportSession();

	const openList = $derived(
		page.route.id === '/categories' ? page.url.searchParams.get('id') : null
	);
	const openTable = $derived(page.route.id === '/table' ? page.url.searchParams.get('name') : null);
</script>

<Sidebar.Root>
	<Sidebar.Header class="gap-3 p-3">
		<div class="flex items-center gap-2.5">
			<Logo class="size-7 shrink-0" {...{ [SPLASH_TARGET]: '' }} />
			<span class="text-base font-semibold tracking-tight">Fidashy</span>
		</div>
		<Button href={resolve('/import')} class="w-full">
			<PlusIcon data-icon="inline-start" />
			{session.files.length > 0 ? 'Continue import' : 'Import CSV'}
		</Button>
	</Sidebar.Header>
	<Sidebar.Content>
		<StructureNav />
		{#if catalog.tables.length + categories.lists.length > 0}
			<SidebarSection title="Tables" count={catalog.tables.length + categories.lists.length}>
				{#each catalog.tables as table (table.name)}
					<Sidebar.MenuItem>
						<Sidebar.MenuButton isActive={openTable === table.name}>
							{#snippet child({ props })}
								<a
									href="{resolve('/table')}?name={encodeURIComponent(table.name)}"
									title={table.name}
									{...props}
								>
									<TableIcon {table} />
									<span class="truncate">{table.name}</span>
									<span class="ml-auto text-xs text-muted-foreground tabular-nums">
										{formatCompact(table.rowCount)}
									</span>
								</a>
							{/snippet}
						</Sidebar.MenuButton>
					</Sidebar.MenuItem>
				{/each}
				{#each categories.lists as list (list.id)}
					<Sidebar.MenuItem>
						<Sidebar.MenuButton isActive={openList === list.id}>
							{#snippet child({ props })}
								<a
									href="{resolve('/categories')}?id={list.id}"
									title="Categories: {list.name}"
									{...props}
								>
									<TagsIcon />
									<span class="truncate">{list.name}</span>
									<span class="ml-auto text-xs text-muted-foreground tabular-nums">
										{list.categories.length}
									</span>
								</a>
							{/snippet}
						</Sidebar.MenuButton>
					</Sidebar.MenuItem>
				{/each}
			</SidebarSection>
		{/if}
		<DashboardNav />
	</Sidebar.Content>
	<Sidebar.Footer>
		<Button variant="ghost" size="sm" class="justify-start" onclick={() => (ai.configuring = true)}>
			<SparklesIcon data-icon="inline-start" /> AI models
			{#if ai.download}
				<span class="ml-auto text-muted-foreground tabular-nums">
					{formatPercent(ai.download.done, ai.download.total)}
				</span>
			{/if}
		</Button>
		<Button variant="ghost" size="sm" class="justify-start" onclick={toggleMode}>
			{#if mode.current === 'dark'}
				<SunIcon data-icon="inline-start" /> Light theme
			{:else}
				<MoonIcon data-icon="inline-start" /> Dark theme
			{/if}
		</Button>
	</Sidebar.Footer>
</Sidebar.Root>
