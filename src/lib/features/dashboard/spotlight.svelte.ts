import type { Chart } from '#lib/api/index.ts';
import type { PointRows } from '#lib/features/chart/drill.ts';

/** How long the pointer has to stay on a point. Moving across a chart should not read anything. */
const REST = 120;

/** A point of a chart that limits the other charts of the same table. */
interface Selection {
	source: Chart;
	rows: PointRows;
}

/**
 * The rows that the user looks at. A click keeps a point selected, and the pointer previews one. A
 * chart that is limited by a selection can have the next one, which then narrows the rows further.
 */
export class Spotlight {
	/** In the order of the clicks. */
	#kept = $state.raw<Selection[]>([]);
	#preview = $state.raw<Selection | null>(null);
	#timer: ReturnType<typeof setTimeout> | undefined;

	/** The pointer moved to another point of a chart, or between its points. */
	aim(source: Chart, rows: PointRows | null) {
		clearTimeout(this.#timer);
		if (this.selected(source)) return;
		// The gap between two bars should not bring back all rows either.
		this.#timer = setTimeout(() => (this.#preview = rows && { source, rows }), REST);
	}

	/** The pointer left the chart. The next one has to be whole again when the pointer gets there. */
	leave() {
		clearTimeout(this.#timer);
		this.#preview = null;
	}

	/** Keeps a point selected until `release`. */
	keep(source: Chart, rows: PointRows) {
		this.release(source);
		this.#kept = [...this.#kept, { source, rows }];
	}

	/** Undoes the selection of a chart, and the later ones that were made among its rows. */
	release(source: Chart) {
		this.leave();
		const start = this.#kept.findIndex((other) => other.source.id === source.id);
		if (start < 0) return;
		const { table } = source.spec;
		this.#kept = this.#kept.filter(
			(other, index) => index < start || other.source.spec.table !== table
		);
	}

	/** The point that is selected in a chart. */
	selected({ id }: Chart): PointRows | null {
		return this.#kept.find(({ source }) => source.id === id)?.rows ?? null;
	}

	/** The rows that a chart should be limited to, if any. */
	on(chart: Chart): PointRows | null {
		const steps = this.#preview ? [...this.#kept, this.#preview] : this.#kept;
		// A chart with a selection stays as it was at the click.
		const own = steps.findIndex(({ source }) => source.id === chart.id);
		const limits = (own < 0 ? steps : steps.slice(0, own)).filter(
			({ source }) => source.spec.table === chart.spec.table
		);
		if (limits.length === 0) return null;
		return {
			name: limits.map(({ rows }) => rows.name).join(', '),
			filters: limits.flatMap(({ source, rows }) => [...source.spec.filters, ...rows.filters])
		};
	}
}
