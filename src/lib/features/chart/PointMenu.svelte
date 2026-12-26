<script lang="ts">
	import type { Snippet } from 'svelte';
	import * as ContextMenu from '#lib/components/ui/context-menu/index.ts';
	import type { PointRef } from './drill.ts';

	interface Props {
		/** Finds the point under the pointer. */
		locate: (event: MouseEvent) => PointRef | null;
		describe: (point: PointRef) => string;
		onpick: (point: PointRef) => void;
		children: Snippet;
	}

	/** Opens a menu with a right click on a point of the chart. */
	let { locate, describe, onpick, children }: Props = $props();

	let target = $state.raw<PointRef | null>(null);

	/** The part that was clicked, then all categories together, then the whole group of a row. */
	const choices = $derived.by(() => {
		if (!target) return [];
		const choices = [target];
		if (target.point === null) return choices;
		if (target.series !== null) choices.push({ ...target, series: null });
		if (target.detail != null) choices.push({ point: target.point, series: null });
		return choices;
	});

	function aim(event: MouseEvent) {
		target = locate(event);
		// There is nothing to choose between the points.
		if (!target) {
			event.preventDefault();
			event.stopPropagation();
		}
	}
</script>

<div class="min-h-0 w-full flex-1" role="presentation" oncontextmenucapture={aim}>
	<ContextMenu.Root>
		<ContextMenu.Trigger class="block size-full">{@render children()}</ContextMenu.Trigger>
		<ContextMenu.Content class="max-w-80">
			<ContextMenu.Group>
				{#each choices as choice (choice)}
					<ContextMenu.Item onSelect={() => onpick(choice)}>
						<span class="truncate">Show rows of “{describe(choice)}”</span>
					</ContextMenu.Item>
				{/each}
			</ContextMenu.Group>
		</ContextMenu.Content>
	</ContextMenu.Root>
</div>
