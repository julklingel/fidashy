<script lang="ts">
	import * as AlertDialog from '#lib/components/ui/alert-dialog/index.ts';
	import { quoted } from '#lib/format.ts';
	import type { ColumnActions } from './column-actions.svelte.ts';

	let { actions }: { actions: ColumnActions } = $props();

	const target = $derived(actions.deleting);
	const users = $derived(target ? actions.catalog.linkedTo(target.table.name, target.column) : []);
</script>

<AlertDialog.Root
	bind:open={() => target !== null, (open) => !open && !actions.busy && (actions.deleting = null)}
>
	<AlertDialog.Content>
		{#if target}
			<AlertDialog.Header>
				<AlertDialog.Title>Delete the column “{target.column}”?</AlertDialog.Title>
				<AlertDialog.Description>
					{#if target.table.linked}
						It is removed from “{target.table.name}”. The source tables keep their columns and
						values.
					{:else}
						All its values in “{target.table.name}” are removed. This cannot be undone.
						{#if users.length > 0}
							They also disappear from {quoted(users)}, which {users.length === 1 ? 'is' : 'are'} linked
							to this column.
						{/if}
					{/if}
				</AlertDialog.Description>
			</AlertDialog.Header>
		{/if}
		<AlertDialog.Footer>
			<AlertDialog.Cancel disabled={actions.busy}>Cancel</AlertDialog.Cancel>
			<AlertDialog.Action
				variant="destructive"
				disabled={actions.busy}
				onclick={() => actions.drop()}
			>
				Delete column
			</AlertDialog.Action>
		</AlertDialog.Footer>
	</AlertDialog.Content>
</AlertDialog.Root>
