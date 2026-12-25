<script lang="ts">
	import CategoryMenu from './CategoryMenu.svelte';
	import type { CategoryEditing } from './editing.svelte.ts';
	import SimilarDialog from './SimilarDialog.svelte';

	/** What opens when the category of a row in a table is clicked and changed. */
	let { editing }: { editing: CategoryEditing } = $props();
</script>

<CategoryMenu {editing} />
{#if editing.proposal}
	<SimilarDialog {editing} proposal={editing.proposal} />
{/if}
