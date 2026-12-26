import { resolve } from '$app/paths';
import type { Chart } from '#lib/api/index.ts';
import { describeSpec } from '#lib/features/chart/spec.ts';
import { openWindow } from '#lib/window.ts';

/** Opens a chart in a window of its own. The capability `chart` in `src-tauri` belongs to the label. */
export function openChartWindow(dashboardId: string, chart: Chart): Promise<void> {
	const query = new URLSearchParams({ dashboard: dashboardId, id: chart.id });
	const isCard = chart.spec.kind === 'card';
	return openWindow({
		label: `chart-${chart.id}`,
		url: `${resolve('/chart')}?${query}`,
		title: chart.title || describeSpec(chart.spec),
		width: isCard ? 400 : 760,
		height: isCard ? 240 : 520,
		minWidth: 280,
		minHeight: 180
	});
}
