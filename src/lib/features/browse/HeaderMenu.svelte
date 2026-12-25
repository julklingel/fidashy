<script lang="ts">
	import type { Snippet } from 'svelte';
	import type { TableColumn } from '#lib/api/index.ts';
	import * as ContextMenu from '#lib/components/ui/context-menu/index.ts';
	import type { Direction } from './column-layout.ts';

	interface Props {
		/** The column that was clicked, or `null` next to the columns. */
		column: TableColumn | null;
		/** The names of the columns on screen, from left to right. */
		shown: string[];
		hidden: string[];
		/** What else can be done with the column. */
		actions?: Snippet<[TableColumn | null]>;
		onmove: (column: string, to: Direction) => void;
		onhide: (column: string) => void;
		onshow: (columns: string[]) => void;
	}

	/** What a right click on the header of a table offers. */
	let { column, shown, hidden, actions, onmove, onhide, onshow }: Props = $props();

	const moves: { to: Direction; label: string }[] = [
		{ to: 'left', label: 'Move left' },
		{ to: 'right', label: 'Move right' },
		{ to: 'start', label: 'Move to start' },
		{ to: 'end', label: 'Move to end' }
	];
	const isPossible = (to: Direction) =>
		column?.name !== (to === 'left' || to === 'start' ? shown[0] : shown.at(-1));
</script>

{#if column}
	<ContextMenu.Label class="truncate">{column.name}</ContextMenu.Label>
{/if}
{#if actions}
	<ContextMenu.Group>{@render actions(column)}</ContextMenu.Group>
{/if}
{#if column}
	{#if actions}<ContextMenu.Separator />{/if}
	<ContextMenu.Group>
		{#each moves as { to, label } (to)}
			<ContextMenu.Item disabled={!isPossible(to)} onSelect={() => onmove(column.name, to)}>
				{label}
			</ContextMenu.Item>
		{/each}
	</ContextMenu.Group>
	<ContextMenu.Separator />
	<ContextMenu.Group>
		<ContextMenu.Item disabled={shown.length === 1} onSelect={() => onhide(column.name)}>
			Hide column
		</ContextMenu.Item>
	</ContextMenu.Group>
{/if}
<ContextMenu.Group>
	<ContextMenu.Sub>
		<ContextMenu.SubTrigger disabled={hidden.length === 0}>
			Show hidden column
		</ContextMenu.SubTrigger>
		<ContextMenu.SubContent class="max-h-72 max-w-72 overflow-y-auto">
			<ContextMenu.Group>
				{#each hidden as name (name)}
					<ContextMenu.Item onSelect={() => onshow([name])}>
						<span class="truncate">{name}</span>
					</ContextMenu.Item>
				{/each}
			</ContextMenu.Group>
			<ContextMenu.Separator />
			<ContextMenu.Group>
				<ContextMenu.Item onSelect={() => onshow(hidden)}>Show all</ContextMenu.Item>
			</ContextMenu.Group>
		</ContextMenu.SubContent>
	</ContextMenu.Sub>
</ContextMenu.Group>
