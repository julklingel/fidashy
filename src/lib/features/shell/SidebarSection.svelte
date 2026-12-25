<script lang="ts">
	import ChevronRightIcon from '@lucide/svelte/icons/chevron-right';
	import type { Snippet } from 'svelte';
	import * as Collapsible from '#lib/components/ui/collapsible/index.ts';
	import * as Sidebar from '#lib/components/ui/sidebar/index.ts';
	import { formatNumber } from '#lib/format.ts';

	interface Props {
		title: string;
		/** Shown while the section is closed. */
		count: number;
		/** The `Sidebar.MenuItem`s. */
		children: Snippet;
	}

	/** A list in the sidebar whose heading opens and closes it. The choice survives a restart. */
	let { title, count, children }: Props = $props();

	const key = $derived(`sidebar-closed:${title}`);
	let open = $derived(localStorage.getItem(key) === null);

	function setOpen(next: boolean) {
		open = next;
		if (next) localStorage.removeItem(key);
		else localStorage.setItem(key, 'true');
	}
</script>

<Collapsible.Root bind:open={() => open, setOpen}>
	<Sidebar.Group>
		<Sidebar.GroupLabel class="w-full gap-1 hover:bg-sidebar-accent">
			{#snippet child({ props })}
				<Collapsible.Trigger {...props}>
					{title}
					<ChevronRightIcon class={['transition-transform', open && 'rotate-90']} />
					{#if !open}
						<span class="ml-auto tabular-nums">{formatNumber(count)}</span>
					{/if}
				</Collapsible.Trigger>
			{/snippet}
		</Sidebar.GroupLabel>
		<Collapsible.Content>
			<Sidebar.GroupContent>
				<Sidebar.Menu>{@render children()}</Sidebar.Menu>
			</Sidebar.GroupContent>
		</Collapsible.Content>
	</Sidebar.Group>
</Collapsible.Root>
