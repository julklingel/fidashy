<script lang="ts">
	import type { ColumnType } from '#lib/api/index.ts';
	import { cn } from '#lib/utils.ts';
	import { columnTypes } from './column-type.ts';

	let { type, class: className }: { type: ColumnType; class?: string } = $props();

	const Icon = $derived(columnTypes[type].icon);
</script>

<Icon
	class={cn('size-3.5 shrink-0 text-muted-foreground', className)}
	aria-label={columnTypes[type].label}
/>
