<script lang="ts">
	import { formatValue } from './labels.ts';

	/** `null` if there are no rows to combine. */
	let { value }: { value: number | null } = $props();

	const text = $derived(value === null ? '–' : formatValue(value));
</script>

<!-- The same size on all small cards, and larger if there is more room. A digit is about 0.6 times as wide as it is high. -->
<div class="@container-size flex size-full items-center justify-center" data-selectable>
	<p
		class="truncate leading-none font-semibold tracking-tight tabular-nums"
		style:font-size="clamp(1rem, {Math.round(150 / text.length)}cqw, max(2.25rem, 45cqh))"
		title={text}
	>
		{text}
	</p>
</div>
