<script lang="ts">
	import GripVerticalIcon from '@lucide/svelte/icons/grip-vertical';
	import SquareFunctionIcon from '@lucide/svelte/icons/square-function';
	import type { Attachment } from 'svelte/attachments';
	import { resolve } from '$app/paths';
	import type { ColumnType, Position, Table, TableColumn } from '#lib/api/index.ts';
	import { Badge } from '#lib/components/ui/badge/index.ts';
	import { Button } from '#lib/components/ui/button/index.ts';
	import * as ContextMenu from '#lib/components/ui/context-menu/index.ts';
	import { columnTypeNames, columnTypes } from '#lib/features/catalog/column-type.ts';
	import ColumnTypeIcon from '#lib/features/catalog/ColumnTypeIcon.svelte';
	import { columnKey, normalize } from '#lib/features/catalog/links.ts';
	import TableMenu from '#lib/features/catalog/TableMenu.svelte';
	import { count } from '#lib/format.ts';
	import { cn } from '#lib/utils.ts';
	import { card } from './layout.ts';

	interface Props {
		table: Table;
		structureId: string;
		position: Position;
		/** Normalized names of columns that other tables have too. */
		shared: Set<string>;
		/** Keys of the columns that are highlighted. */
		highlighted: Set<string>;
		dragged: boolean;
		/** Makes the header a handle for moving the card. */
		drag: Attachment<HTMLElement>;
		onnudge: (dx: number, dy: number) => void;
		/** Takes the table out of the structure. */
		onremove: () => void;
		onhover: (column: string | null) => void;
		onchangetype: (column: string, type: ColumnType | null) => void;
		oneditformula: (column: TableColumn) => void;
		ondelete: (column: string) => void;
	}

	let {
		table,
		structureId,
		position,
		shared,
		highlighted,
		dragged,
		drag,
		onnudge,
		onremove,
		onhover,
		onchangetype,
		oneditformula,
		ondelete
	}: Props = $props();

	const STEP = 16;
	const arrows: Record<string, [number, number]> = {
		ArrowLeft: [-STEP, 0],
		ArrowRight: [STEP, 0],
		ArrowUp: [0, -STEP],
		ArrowDown: [0, STEP]
	};

	/** The column that was clicked with the right button. All columns share one menu. */
	let target = $state<string | null>(null);
	const calculated = $derived(
		table.columns.find((column) => column.name === target && column.formula)
	);
	const targetType = $derived.by(() => {
		const linked = table.linked?.columns.find((column) => column.name === target);
		if (linked && linked.type === null) return 'source';
		return table.columns.find((column) => column.name === target)?.type;
	});

	function nudge(event: KeyboardEvent) {
		const step = arrows[event.key];
		if (!step) return;
		event.preventDefault();
		onnudge(...step);
	}
</script>

<article
	class={cn(
		'absolute top-0 left-0 overflow-hidden rounded-lg border bg-card',
		dragged && 'z-10 shadow-lg'
	)}
	style:width="{card.width}px"
	style:transform="translate({position.x}px, {position.y}px)"
>
	<header
		class={cn(
			'flex touch-none items-center gap-1 border-b pr-2 pl-1',
			dragged ? 'cursor-grabbing' : 'cursor-grab'
		)}
		style:height="{card.header}px"
		{@attach drag}
	>
		<!-- Dragging works on the whole header, and the arrow keys work on this button. -->
		<Button
			variant="ghost"
			size="icon-xs"
			class="pointer-events-none"
			aria-label="Move {table.name} with the arrow keys"
			onkeydown={nudge}
		>
			<GripVerticalIcon />
		</Button>
		<div class="min-w-0 flex-1">
			<h2 class="flex items-center gap-1.5 font-medium">
				<a
					class="truncate rounded-sm outline-none hover:underline focus-visible:ring-2 focus-visible:ring-ring/50"
					href="{resolve('/table')}?name={encodeURIComponent(table.name)}"
					title={table.name}
					draggable="false"
				>
					{table.name}
				</a>
				{#if table.linked}<Badge variant="secondary">Linked</Badge>{/if}
			</h2>
			<p class="truncate text-xs text-muted-foreground tabular-nums">
				{count(table.rowCount, 'row')}, {count(table.columns.length, 'column')}
			</p>
		</div>
		<TableMenu {table} {structureId} {onremove} />
	</header>
	<ContextMenu.Root>
		<ContextMenu.Trigger>
			{#snippet child({ props })}
				<ul {...props} style:padding-block="{card.padding}px">
					{#each table.columns as column (column.name)}
						{const isActive = $derived(
							highlighted.has(columnKey({ table: table.name, column: column.name }))
						)}
						<li
							class={cn(
								'flex items-center gap-2 px-3 transition-colors',
								isActive && 'bg-accent text-accent-foreground'
							)}
							style:height="{card.row}px"
							data-highlighted={isActive || undefined}
							onpointerenter={() => onhover(column.name)}
							onpointerleave={() => onhover(null)}
							oncontextmenu={() => (target = column.name)}
						>
							{#if column.formula}
								<SquareFunctionIcon
									class="size-3.5 shrink-0 text-primary"
									aria-label="Calculated"
								/>
							{:else}
								<ColumnTypeIcon type={column.type} />
							{/if}
							<span class="min-w-0 truncate" title={column.name}>{column.name}</span>
							{#if !table.linked && shared.has(normalize(column.name))}
								<span
									class="size-1.5 shrink-0 rounded-full bg-current text-primary"
									title="Other tables in this structure have this column too"
								></span>
							{/if}
							<span class="ml-auto shrink-0 text-xs text-muted-foreground">
								{columnTypes[column.type].label}
							</span>
						</li>
					{/each}
				</ul>
			{/snippet}
		</ContextMenu.Trigger>
		<ContextMenu.Content class="w-48">
			{#if target !== null}
				{const column = $derived(target)}
				<ContextMenu.Label class="truncate">{column}</ContextMenu.Label>
				<ContextMenu.Group>
					{#if calculated}
						<ContextMenu.Item onSelect={() => oneditformula(calculated)}>
							Edit formula…
						</ContextMenu.Item>
					{:else}
						<ContextMenu.Sub>
							<ContextMenu.SubTrigger>Change type</ContextMenu.SubTrigger>
							<ContextMenu.SubContent>
								<ContextMenu.RadioGroup value={targetType}>
									{#if table.linked}
										<ContextMenu.RadioItem
											value="source"
											closeOnSelect
											onSelect={() => targetType !== 'source' && onchangetype(column, null)}
										>
											Same as the sources
										</ContextMenu.RadioItem>
									{/if}
									{#each columnTypeNames as type (type)}
										<ContextMenu.RadioItem
											value={type}
											closeOnSelect
											onSelect={() => targetType !== type && onchangetype(column, type)}
										>
											<ColumnTypeIcon {type} />
											{columnTypes[type].label}
										</ContextMenu.RadioItem>
									{/each}
								</ContextMenu.RadioGroup>
							</ContextMenu.SubContent>
						</ContextMenu.Sub>
					{/if}
				</ContextMenu.Group>
				<ContextMenu.Separator />
				<ContextMenu.Group>
					<ContextMenu.Item
						variant="destructive"
						disabled={table.columns.length === 1}
						onSelect={() => ondelete(column)}
					>
						Delete column…
					</ContextMenu.Item>
				</ContextMenu.Group>
			{/if}
		</ContextMenu.Content>
	</ContextMenu.Root>
</article>
