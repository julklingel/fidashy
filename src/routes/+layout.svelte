<script lang="ts">
	import '../app.css';
	import { ModeWatcher } from 'mode-watcher';
	import { page } from '$app/state';
	import { Toaster } from '#lib/components/ui/sonner/index.ts';
	import { Catalog, provideCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import MainWindow from '#lib/features/shell/MainWindow.svelte';

	let { children } = $props();

	provideCatalog(new Catalog());
</script>

<ModeWatcher />
<Toaster position="bottom-center" />

{#if page.route.id === '/rows'}
	<!-- A window of its own, see `openRowsWindow`. -->
	{@render children()}
{:else}
	<MainWindow>{@render children()}</MainWindow>
{/if}
