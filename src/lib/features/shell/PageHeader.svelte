<script lang="ts">
	import type { Snippet } from 'svelte';
	import * as Sidebar from '#lib/components/ui/sidebar/index.ts';

	interface Props {
		title: string;
		detail?: string;
		actions?: Snippet;
	}

	let { title, detail, actions }: Props = $props();
</script>

<header class="flex h-12 shrink-0 items-center gap-2 border-b px-3">
	<Sidebar.Trigger />
	<h1 class="max-w-2/3 shrink-0 truncate font-medium">{title}</h1>
	{#if detail}
		<span class="min-w-0 truncate text-xs text-muted-foreground tabular-nums">{detail}</span>
	{/if}
	<div class="ml-auto flex shrink-0 items-center gap-2">{@render actions?.()}</div>
</header>
