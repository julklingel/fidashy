<script lang="ts">
	import LayoutGridIcon from '@lucide/svelte/icons/layout-grid';
	import Link2Icon from '@lucide/svelte/icons/link-2';
	import MoonIcon from '@lucide/svelte/icons/moon';
	import PlusIcon from '@lucide/svelte/icons/plus';
	import SunIcon from '@lucide/svelte/icons/sun';
	import Table2Icon from '@lucide/svelte/icons/table-2';
	import { mode, toggleMode } from 'mode-watcher';
	import { resolve } from '$app/paths';
	import { page } from '$app/state';
	import Logo from '#lib/components/Logo.svelte';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as Sidebar from '#lib/components/ui/sidebar/index.ts';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import DashboardNav from '#lib/features/dashboard/DashboardNav.svelte';
	import { useImportSession } from '#lib/features/import/session.svelte.ts';
	import { formatCompact } from '#lib/format.ts';
	import SidebarSection from './SidebarSection.svelte';
	import { SPLASH_TARGET } from './splash.ts';

	const catalog = useCatalog();
	const session = useImportSession();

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
		<Sidebar.Group>
			<Sidebar.GroupContent>
				<Sidebar.Menu>
					<Sidebar.MenuItem>
						<Sidebar.MenuButton isActive={page.route.id === '/'}>
							{#snippet child({ props })}
								<a href={resolve('/')} {...props}><LayoutGridIcon /> Structure</a>
							{/snippet}
						</Sidebar.MenuButton>
					</Sidebar.MenuItem>
				</Sidebar.Menu>
			</Sidebar.GroupContent>
		</Sidebar.Group>
		{#if catalog.tables.length > 0}
			<SidebarSection title="Tables" count={catalog.tables.length}>
				{#each catalog.tables as table (table.name)}
					<Sidebar.MenuItem>
						<Sidebar.MenuButton isActive={openTable === table.name}>
							{#snippet child({ props })}
								<a
									href="{resolve('/table')}?name={encodeURIComponent(table.name)}"
									title={table.name}
									{...props}
								>
									{#if table.linked}<Link2Icon />{:else}<Table2Icon />{/if}
									<span class="truncate">{table.name}</span>
									<span class="ml-auto text-xs text-muted-foreground tabular-nums">
										{formatCompact(table.rowCount)}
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
		<Button variant="ghost" size="sm" class="justify-start" onclick={toggleMode}>
			{#if mode.current === 'dark'}
				<SunIcon data-icon="inline-start" /> Light theme
			{:else}
				<MoonIcon data-icon="inline-start" /> Dark theme
			{/if}
		</Button>
	</Sidebar.Footer>
</Sidebar.Root>
