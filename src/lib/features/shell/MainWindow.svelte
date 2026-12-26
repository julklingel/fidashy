<script lang="ts">
	import { getCurrentWebview } from '@tauri-apps/api/webview';
	import { onMount, type Snippet } from 'svelte';
	import type { Attachment } from 'svelte/attachments';
	import { toast } from 'svelte-sonner';
	import { goto } from '$app/navigation';
	import { resolve } from '$app/paths';
	import * as Sidebar from '#lib/components/ui/sidebar/index.ts';
	import { Ai, provideAi } from '#lib/features/ai/ai.svelte.ts';
	import ModelDialog from '#lib/features/ai/ModelDialog.svelte';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import { announceChanges, onReportedValues } from '#lib/features/catalog/changes.ts';
	import { Categories, provideCategories } from '#lib/features/categorize/categories.svelte.ts';
	import { ChartCache, provideChartCache } from '#lib/features/chart/chart-feed.svelte.ts';
	import { Conversations, provideConversations } from '#lib/features/chat/conversation.svelte.ts';
	import { Dashboards, provideDashboards } from '#lib/features/dashboard/dashboards.svelte.ts';
	import { ImportSession, provideImportSession } from '#lib/features/import/session.svelte.ts';
	import { Structures, provideStructures } from '#lib/features/structure/structures.svelte.ts';
	import AppSidebar from './AppSidebar.svelte';
	import { endSplash } from './splash.ts';

	/** The window with the sidebar. */
	let { children }: { children: Snippet } = $props();

	provideChartCache(new ChartCache());
	void provideDashboards(new Dashboards()).refresh();

	const catalog = useCatalog();
	const categories = provideCategories(new Categories());
	const ai = provideAi(new Ai(() => catalog.valuesChanged()));
	void ai.refresh();
	provideConversations(new Conversations());
	const session = provideImportSession(new ImportSession(catalog));
	const structures = provideStructures(new Structures());
	const loading = Promise.all([catalog.refresh(), structures.refresh()]);

	onMount(() => void endSplash(loading));
	onMount(() => onReportedValues((by) => catalog.valuesChanged(by)));

	$effect(() => {
		if (catalog.version > 0) {
			void announceChanges(catalog.changedBy);
			// Renaming a table or deleting a column also affects its categories and structures.
			void categories.refresh();
			void structures.refresh();
		}
	});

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
	<!-- Mounted when it opens, so that it is on top of the form that needs the model. -->
	{#if ai.configuring}<ModelDialog />{/if}
</Sidebar.Provider>
