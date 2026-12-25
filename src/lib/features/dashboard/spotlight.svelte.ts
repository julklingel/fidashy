import type { Chart } from '#lib/api/index.ts';
import type { PointRows } from '#lib/features/chart/drill.ts';

/** How long the pointer has to stay on a point. Moving across a chart should not read anything. */
const REST = 120;

/** Follows the pointer: the rows behind its point are in focus in all other charts of the table. */
export class Spotlight {
	#current = $state.raw<{ source: Chart; rows: PointRows } | null>(null);
	#timer: ReturnType<typeof setTimeout> | undefined;

	/** The pointer moved to another point of a chart, or between its points. */
	aim(source: Chart, rows: PointRows | null) {
		clearTimeout(this.#timer);
		// The gap between two bars should not bring back all rows either.
		this.#timer = setTimeout(() => (this.#current = rows && { source, rows }), REST);
	}

	/** The pointer left the chart. The next one has to be whole again when the pointer gets there. */
	clear() {
		clearTimeout(this.#timer);
		this.#current = null;
	}

	/** The rows that a chart should be limited to, if any. */
	on(chart: Chart): PointRows | null {
		if (!this.#current) return null;
		const { source, rows } = this.#current;
		return source.id !== chart.id && source.spec.table === chart.spec.table ? rows : null;
	}
}
