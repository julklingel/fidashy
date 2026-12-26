<script lang="ts">
	import { toast } from 'svelte-sonner';
	import {
		messageOf,
		type ColumnLink,
		type Position,
		type Table,
		type TableColumn
	} from '#lib/api/index.ts';
	import FormulaDialog from '#lib/features/calculate/FormulaDialog.svelte';
	import { useCatalog } from '#lib/features/catalog/catalog.svelte.ts';
	import { columnKey, relatedColumns, sharedColumns } from '#lib/features/catalog/links.ts';
	import { cn } from '#lib/utils.ts';
	import ChangeTypeDialog from './ChangeTypeDialog.svelte';
	import { ColumnActions } from './column-actions.svelte.ts';
	import DeleteColumnDialog from './DeleteColumnDialog.svelte';
	import { draggable } from './draggable.ts';
	import { arrange, columnOffset, connection, extent, type PlacedTable } from './layout.ts';
	import { useStructures } from './structures.svelte.ts';
	import TableCard from './TableCard.svelte';

	interface Props {
		structureId: string;
		/** All tables of the structure. */
		tables: PlacedTable[];
		/** The ones to show. If these are not all, they are shown side by side and stay put. */
		found: PlacedTable[];
	}

	let { structureId, tables: all, found: tables }: Props = $props();

	const catalog = useCatalog();
	const structures = useStructures();
	const actions = new ColumnActions(catalog);

	const filtered = $derived(tables.length < all.length);

	/** The calculated column whose formula is open. */
	let formula = $state.raw<{ table: Table; column: TableColumn } | null>(null);

	let viewport = $state<HTMLElement>();
	let width = $state(0);
	let hovered = $state.raw<ColumnLink | null>(null);
	/** The table that is being moved. It is only saved once it has arrived. */
	let moving = $state.raw<{ table: string; position: Position } | null>(null);

	const shared = $derived(sharedColumns(all));
	const highlighted = $derived(
		hovered && !moving ? relatedColumns(tables, hovered) : new Set<string>()
	);
	const arranged = $derived(
		arrange(filtered ? tables.map((table) => ({ ...table, position: null })) : tables, width)
	);
	const positions = $derived(
		moving ? new Map(arranged).set(moving.table, moving.position) : arranged
	);
	const size = $derived(extent(tables, positions));

	const lines = $derived.by(() => {
		const rows = new Map<string, Position>();
		for (const table of tables) {
			const position = positions.get(table.name);
			if (!position) continue;
			for (const [index, column] of table.columns.entries()) {
				const key = columnKey({ table: table.name, column: column.name });
				rows.set(key, { x: position.x, y: position.y + columnOffset(index) });
			}
		}
		return tables.flatMap(({ name: table, linked }) =>
			(linked?.columns ?? []).flatMap(({ name: column, links }) =>
				links.flatMap((link) => {
					const source = columnKey(link);
					const target = columnKey({ table, column });
					const from = rows.get(source);
					const to = rows.get(target);
					if (!from || !to) return [];
					return { key: source + target, source, target, path: connection(from, to) };
				})
			)
		);
	});
	const isActive = (line: { source: string; target: string }) =>
		highlighted.has(line.source) && highlighted.has(line.target);

	const inside = ({ x, y }: Position): Position => ({ x: Math.max(0, x), y: Math.max(0, y) });

	function dragOf(table: string) {
		let origin: Position = { x: 0, y: 0 };
		let scroll: Position = { x: 0, y: 0 };
		const scrolled = () => ({ x: viewport?.scrollLeft ?? 0, y: viewport?.scrollTop ?? 0 });
		return draggable({
			onstart() {
				origin = positions.get(table) ?? origin;
				scroll = scrolled();
			},
			onmove(dx, dy) {
				if (filtered) return;
				const now = scrolled();
				const position = inside({
					x: origin.x + dx + now.x - scroll.x,
					y: origin.y + dy + now.y - scroll.y
				});
				moving = { table, position };
			},
			onend: () => void drop()
		});
	}

	/** Saves all positions, so the tables that were not moved do not jump into the gap. */
	async function drop() {
		if (!moving) return;
		const saving = structures.savePositions(structureId, positions);
		moving = null;
		try {
			await saving;
		} catch (error) {
			toast.error(messageOf(error));
		}
	}

	async function remove(table: string) {
		try {
			await structures.removeTable(structureId, table);
		} catch (error) {
			toast.error(messageOf(error));
		}
	}

	function nudge(table: string, dx: number, dy: number) {
		const from = positions.get(table);
		if (!from || filtered) return;
		moving = { table, position: inside({ x: from.x + dx, y: from.y + dy }) };
		void drop();
	}
</script>

<div class="min-h-0 flex-1 overflow-auto" bind:this={viewport} bind:clientWidth={width}>
	{#if width > 0}
		<div class="relative" style:width="{size.width}px" style:height="{size.height}px">
			<svg
				class="pointer-events-none absolute inset-0 size-full overflow-visible fill-none"
				aria-hidden="true"
			>
				{#each lines as line (line.key)}
					<path
						d={line.path}
						class={cn(
							'transition-colors',
							isActive(line) ? 'stroke-current stroke-2 text-primary' : 'stroke-input',
							highlighted.size > 0 && !isActive(line) && 'opacity-40'
						)}
					/>
				{/each}
			</svg>
			{#each tables as table (table.name)}
				<TableCard
					{table}
					{structureId}
					position={positions.get(table.name) ?? { x: 0, y: 0 }}
					{shared}
					{highlighted}
					dragged={moving?.table === table.name}
					drag={dragOf(table.name)}
					onnudge={(dx, dy) => nudge(table.name, dx, dy)}
					onremove={() => void remove(table.name)}
					onhover={(column) => (hovered = column === null ? null : { table: table.name, column })}
					onchangetype={(column, type) => actions.changeType(table, column, type)}
					oneditformula={(column) => (formula = { table, column })}
					ondelete={(column) => (actions.deleting = { table, column })}
				/>
			{/each}
		</div>
	{/if}
</div>

<DeleteColumnDialog {actions} />
<ChangeTypeDialog {actions} />
{#if formula}
	<FormulaDialog
		{...formula}
		onsaved={() => {
			formula = null;
			void catalog.refresh();
		}}
		onclose={() => (formula = null)}
	/>
{/if}
