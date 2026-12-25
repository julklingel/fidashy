<script lang="ts">
	import '../app.css';
	import { getCurrentWebview } from '@tauri-apps/api/webview';
	import { ModeWatcher } from 'mode-watcher';
	import { onMount } from 'svelte';
	import type { Attachment } from 'svelte/attachments';
	import { toast } from 'svelte-sonner';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import * as Sidebar from '#lib/components/ui/sidebar/index.ts';
	import { Toaster } from '#lib/components/ui/sonner/index.ts';
	import { Catalog, provideCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import { ChartCache, provideChartCache } from '#lib/features/chart/chart-feed.svelte.ts';
	import { Dashboards, provideDashboards } from '#lib/features/dashboard/dashboards.svelte.ts';
	import { ImportSession, provideImportSession } from '#lib/features/import/session.svelte.ts';
	import AppSidebar from '#lib/features/shell/AppSidebar.svelte';
	import { endSplash } from '#lib/features/shell/splash.ts';

	let { children } = $props();

	provideChartCache(new ChartCache());
	void provideDashboards(new Dashboards()).refresh();

	const catalog = provideCatalog(new Catalog());
	const session = provideImportSession(new ImportSession(catalog));
	const loading = catalog.refresh();

	onMount(() => void endSplash(loading));

	/** Files can be dropped anywhere in the window. Only Tauri knows their real paths. */
	const acceptDrops: Attachment = () => {
		const listening = getCurrentWebview().onDragDropEvent(({ payload }) => {
			if (payload.type === 'enter') session.dropping = true;
			if (payload.type === 'leave' || payload.type === 'drop') session.dropping = false;
			if (payload.type === 'drop' && payload.paths.length > 0) {
				if (session.locked) {
					toast.info('Wait until the current import is saved, then drop the files again.');
					return;
				}
				session.add(payload.paths);
				void goto(resolve('/import'));
			}
		});
		return () => void listening.then((stop) => stop());
	};
</script>

<ModeWatcher />
<Toaster position="bottom-center" />

<Sidebar.Provider class="h-svh" {@attach acceptDrops}>
	<AppSidebar />
	<main class="relative flex h-svh min-w-0 flex-1 flex-col">
		{@render children()}
		{#if session.dropping}
			<div
				class="pointer-events-none absolute inset-2 z-50 grid place-items-center rounded-lg border-2 border-dashed border-primary bg-background/90"
			>
				<p class="text-base font-medium">Drop CSV files to import them</p>
			</div>
		{/if}
	</main>
</Sidebar.Provider>
