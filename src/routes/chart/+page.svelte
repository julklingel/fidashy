<script lang="ts">
	import { onMount } from 'svelte';
	import { page } from '$app/state';
	import { ChartCache, provideChartCache } from '#lib/features/chart/chart-feed.svelte.ts';
	import ChartWindow from '#lib/features/dashboard/ChartWindow.svelte';
	import { skipSplash } from '#lib/features/shell/splash.ts';

	/** A window of its own, without the sidebar. `openChartWindow` opens it. */
	provideChartCache(new ChartCache());
	const query = page.url.searchParams;

	onMount(skipSplash);
</script>

<main class="flex h-svh min-w-0 flex-col">
	<ChartWindow dashboardId={query.get('dashboard') ?? ''} chartId={query.get('id') ?? ''} />
</main>
